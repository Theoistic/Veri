//! `Span`: start and end in bytes; line and column computed on demand.

/// A stretch of the program text: the byte offset of its first byte and the
/// byte offset just after its last.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Span {
    /// The byte offset of the first byte.
    pub start: u32,
    /// The byte offset just after the last byte.
    pub end: u32,
}

impl Span {
    /// The span from `start` to `end`.
    pub const fn new(start: u32, end: u32) -> Span {
        Span { start, end }
    }

    /// An empty span at `offset`.
    pub const fn at(offset: u32) -> Span {
        Span {
            start: offset,
            end: offset,
        }
    }

    /// The smallest span that holds both.
    pub fn to(self, other: Span) -> Span {
        Span {
            start: self.start.min(other.start),
            end: self.end.max(other.end),
        }
    }

    /// The line and column of the start of the span in `source`, as an error
    /// gives them: see [`line_column`].
    pub fn line_column(self, source: &str) -> (u32, u32) {
        line_column(source, self.start)
    }

    /// The text the span covers, or `""` when it does not fit `source`.
    pub fn text(self, source: &str) -> &str {
        source
            .get(self.start as usize..self.end as usize)
            .unwrap_or("")
    }
}

/// The byte-order mark, skipped at the very start of a program.
pub(crate) const BYTE_ORDER_MARK: char = '\u{FEFF}';

/// The line and column of the byte at `offset` in `source`, both counted from 1.
///
/// Lines are counted by line feed. The column counts the characters a reader
/// sees (`crate::unicode::grapheme_count`) before the offset on its line, plus
/// one; a tab counts as one, and a byte-order mark at the very start of the
/// program is not counted. An offset past the end counts as the end, and an
/// offset inside a character as the start of that character.
pub fn line_column(source: &str, offset: u32) -> (u32, u32) {
    let mut at = (offset as usize).min(source.len());
    while at > 0 && !source.is_char_boundary(at) {
        at -= 1;
    }
    let before = source.get(..at).unwrap_or("");
    let line_start = before.rfind('\n').map_or(0, |lf| lf + 1);
    let lines = before.bytes().filter(|&b| b == b'\n').count();
    let mut on_line = before.get(line_start..).unwrap_or("");
    if line_start == 0 {
        on_line = on_line.strip_prefix(BYTE_ORDER_MARK).unwrap_or(on_line);
    }
    let column = crate::unicode::grapheme_count(on_line);
    (
        u32::try_from(lines).unwrap_or(u32::MAX).saturating_add(1),
        u32::try_from(column).unwrap_or(u32::MAX).saturating_add(1),
    )
}
