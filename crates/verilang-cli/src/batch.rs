//! Streaming protocol for hosts. Each input line is one JSON string containing
//! a complete source program. A malformed line cannot affect the next run.
use crate::{ClockOptions, LimitSettings, Setup, SystemClock, configure_with_clock};
use std::io::{self, BufRead, Write};
use verilang_core::report::{Object, array, json_string};

/// Print capabilities without executing any user source.
pub fn capabilities() -> String {
    let functions = array(verilang_core::library::FUNCTIONS.iter().map(|f| {
        Object::new()
            .str("signature", f.signature)
            .str("gives", f.gives)
            .end()
    }));
    Object::new()
        .str("version", env!("CARGO_PKG_VERSION"))
        .num("schema_version", 1)
        .raw(
            "commands",
            r#"["run","check","format","grammar","batch","capabilities"]"#,
        )
        .raw(
            "keywords",
            &array(
                verilang_core::syntax::KEYWORDS
                    .iter()
                    .map(|k| json_string(k.word)),
            ),
        )
        .raw("functions", &functions)
        .end()
        + "\n"
}

fn decode(line: &str) -> Option<String> {
    let mut chars = line
        .trim_matches([' ', '\t', '\r', '\n'])
        .strip_prefix('"')?
        .strip_suffix('"')?
        .chars();
    let mut out = String::new();
    let hex = |chars: &mut std::str::Chars<'_>| -> Option<u32> {
        let mut n = 0;
        for _ in 0..4 {
            n = n * 16 + chars.next()?.to_digit(16)?;
        }
        Some(n)
    };
    while let Some(c) = chars.next() {
        out.push(match c {
            '"' | '\0'..='\x1f' => return None,
            '\\' => match chars.next()? {
                c @ ('"' | '\\' | '/') => c,
                'b' => '\x08',
                'f' => '\x0c',
                'n' => '\n',
                't' => '\t',
                'r' => '\r',
                'u' => {
                    let mut n = hex(&mut chars)?;
                    if (0xd800..=0xdbff).contains(&n) {
                        if chars.next()? != '\\' || chars.next()? != 'u' {
                            return None;
                        }
                        let lo = hex(&mut chars)?;
                        if !(0xdc00..=0xdfff).contains(&lo) {
                            return None;
                        }
                        n = 0x10000 + (n - 0xd800) * 1024 + lo - 0xdc00;
                    }
                    char::from_u32(n)?
                }
                _ => return None,
            },
            c => c,
        });
    }
    Some(out)
}

/// Processes independent programs with the same host configuration.
/// Each response is flushed before waiting for another request.
pub fn stream(
    input: impl BufRead,
    mut output: impl Write,
    system: Option<SystemClock>,
) -> io::Result<()> {
    let clock = ClockOptions {
        system,
        ..ClockOptions::default()
    };
    let mut session = configure_with_clock(&Setup::default(), &LimitSettings::default(), &clock)
        .map_err(io::Error::other)?;
    for line in input.lines() {
        if let Some(source) = decode(&line?) {
            writeln!(output, "{}", session.run(&source).to_json(&source))?;
        } else {
            const INVALID: &str = r#"{"ok":false,"error":{"kind":"invalid_request","message":"expected a JSON string"}}"#;
            writeln!(output, "{INVALID}")?;
        }
        output.flush()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn requests_are_independent() {
        let input = "\"let x = 4\\nanswer x\"\n{}\n\"answer x\"\n\"answer 42\"\n";
        let mut out = Vec::new();
        stream(input.as_bytes(), &mut out, None).unwrap();
        let text = String::from_utf8(out).unwrap();
        let lines: Vec<_> = text.lines().collect();
        assert_eq!(lines.len(), 4);
        for (line, key) in lines
            .iter()
            .zip(["\"4\"", "invalid_request", "unknown_name", "\"42\""])
        {
            assert!(line.contains(key), "{line}");
        }
        assert_eq!(decode(r#""\ud83d\ude00""#).as_deref(), Some("😀"));
        assert_eq!(decode(r#""\ud83d""#), None);
    }
}
