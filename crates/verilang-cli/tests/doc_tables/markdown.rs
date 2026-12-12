//! Reads the parts of a Markdown document that the table tests need:
//! sections, tables, code spans and fenced blocks.

use std::fs;
use std::path::Path;

/// The text of `docs/<name>`, with line feeds only.
pub fn document(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("docs")
        .join(name);
    fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
        .replace("\r\n", "\n")
}

/// The level and text of a heading line, outside a fenced block.
fn heading(line: &str) -> Option<(usize, &str)> {
    let level = line.chars().take_while(|c| *c == '#').count();
    let rest = &line[level..];
    ((1..=6).contains(&level) && rest.starts_with(' ')).then(|| (level, rest.trim()))
}

/// The body of the section with this heading text, up to the next heading
/// of the same level or a higher one. Sections inside it are included.
/// The heading must occur exactly once in the document.
pub fn section(document: &str, title: &str) -> String {
    let mut found: Vec<String> = Vec::new();
    let mut open: Option<(usize, String)> = None;
    let mut fenced = false;
    for line in document.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        }
        if !fenced && let Some((level, text)) = heading(line) {
            if open.as_ref().is_some_and(|(at, _)| level <= *at)
                && let Some((_, body)) = open.take()
            {
                found.push(body);
            }
            if open.is_none() && text == title {
                open = Some((level, String::new()));
                continue;
            }
        }
        if let Some((_, body)) = open.as_mut() {
            body.push_str(line);
            body.push('\n');
        }
    }
    if let Some((_, body)) = open {
        found.push(body);
    }
    assert_eq!(
        found.len(),
        1,
        "the heading {title:?} must occur exactly once, found {}",
        found.len()
    );
    found.remove(0)
}

/// One Markdown table. A cell keeps its markup; `\|` in a cell is read as `|`.
#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    pub header: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

impl Table {
    /// The cells of the column with this header, one per row.
    pub fn column(&self, header: &str) -> Vec<&str> {
        let at = self
            .header
            .iter()
            .position(|h| h == header)
            .unwrap_or_else(|| panic!("no column {header:?} in {:?}", self.header));
        self.rows.iter().map(|row| row[at].as_str()).collect()
    }
}

/// The cells of one table line, or `None` if the line is not one.
fn cells(line: &str) -> Option<Vec<String>> {
    let line = line.trim();
    if !line.starts_with('|') || !line.ends_with('|') || line.len() < 2 {
        return None;
    }
    let mut out = Vec::new();
    let mut cell = String::new();
    let mut chars = line[1..].chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' && chars.peek() == Some(&'|') {
            cell.push('|');
            chars.next();
        } else if c == '|' {
            out.push(cell.trim().to_string());
            cell.clear();
        } else {
            cell.push(c);
        }
    }
    Some(out)
}

fn is_rule(cells: &[String]) -> bool {
    !cells.is_empty()
        && cells
            .iter()
            .all(|c| c.len() >= 3 && c.chars().all(|ch| ch == '-' || ch == ':'))
}

/// Every table in `text`, in order. Tables inside fenced blocks are skipped.
/// A row with a different number of cells from its header is a failure.
pub fn tables(text: &str) -> Vec<Table> {
    let mut out: Vec<Table> = Vec::new();
    let mut fenced = false;
    let mut in_table = false;
    let lines: Vec<&str> = text.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            in_table = false;
        } else if fenced {
        } else if let Some(row) = cells(line) {
            if in_table {
                let table = out.last_mut().unwrap_or_else(|| unreachable!());
                assert_eq!(
                    row.len(),
                    table.header.len(),
                    "a row has {} cells under a header of {}: {line}",
                    row.len(),
                    table.header.len()
                );
                table.rows.push(row);
            } else if lines
                .get(i + 1)
                .and_then(|next| cells(next))
                .is_some_and(|r| is_rule(&r))
            {
                out.push(Table {
                    header: row,
                    rows: Vec::new(),
                });
                in_table = true;
                i += 1;
            }
        } else {
            in_table = false;
        }
        i += 1;
    }
    out
}

/// The one table in `text` with exactly these headers.
pub fn table(text: &str, header: &[&str]) -> Table {
    let mut found: Vec<Table> = tables(text)
        .into_iter()
        .filter(|t| t.header == header)
        .collect();
    assert_eq!(
        found.len(),
        1,
        "expected one table with the header {header:?}, found {}",
        found.len()
    );
    found.remove(0)
}

/// The code spans of a cell or a paragraph, in order, without their marks.
pub fn code_spans(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let run = |from: usize| chars[from..].iter().take_while(|c| **c == '`').count();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] != '`' {
            i += 1;
            continue;
        }
        let marks = run(i);
        let start = i + marks;
        let mut j = start;
        let mut close = None;
        while j < chars.len() {
            if chars[j] == '`' {
                let n = run(j);
                if n == marks {
                    close = Some(j);
                    break;
                }
                j += n;
            } else {
                j += 1;
            }
        }
        let Some(end) = close else { break };
        let mut span: String = chars[start..end].iter().collect();
        // With more than one mark, one space of padding on each side is not content.
        if marks > 1 && span.starts_with(' ') && span.ends_with(' ') && span.len() > 2 {
            span = span[1..span.len() - 1].to_string();
        }
        out.push(span);
        i = end + marks;
    }
    out
}

/// The contents of every fenced block in `text`, in order.
pub fn fenced_blocks(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut open: Option<String> = None;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            match open.take() {
                Some(block) => out.push(block),
                None => open = Some(String::new()),
            }
        } else if let Some(block) = open.as_mut() {
            block.push_str(line);
            block.push('\n');
        }
    }
    assert!(open.is_none(), "a fenced block is never closed");
    out
}

#[test]
fn sections_tables_and_spans_are_read() {
    let text = "# A\n\nintro\n\n## One\n\n| K | V |\n| --- | --- |\n| `a` | `x\\|y`, `z` |\n| | plain |\n\n```\n## Not a heading\n| not | a table |\n| --- | --- |\n```\n\n### Inner\n\nmore\n\n## Two\n\n| K | V |\n| --- | --- |\n| b | c |\n";
    let one = section(text, "One");
    assert!(one.contains("### Inner") && one.contains("more") && !one.contains("| b | c |"));
    let found = tables(&one);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].header, ["K", "V"]);
    assert_eq!(found[0].rows, [["`a`", "`x|y`, `z`"], ["", "plain"]]);
    assert_eq!(found[0].column("V"), ["`x|y`, `z`", "plain"]);
    assert_eq!(code_spans(&found[0].rows[0][1]), ["x|y", "z"]);
    assert_eq!(code_spans("say `` a ` b `` and `c`"), ["a ` b", "c"]);
    assert_eq!(
        fenced_blocks(&one),
        ["## Not a heading\n| not | a table |\n| --- | --- |\n"]
    );
    assert_eq!(table(&section(text, "Two"), &["K", "V"]).rows, [["b", "c"]]);
    assert_eq!(tables(text).len(), 2);
}

#[test]
#[should_panic(expected = "exactly once")]
fn a_missing_section_is_a_failure() {
    section("# A\n\n## One\n", "Three");
}

#[test]
#[should_panic(expected = "cells under a header")]
fn a_ragged_row_is_a_failure() {
    tables("| a | b |\n| --- | --- |\n| 1 | 2 | 3 |\n");
}
