//! Streaming protocol for hosts. Each input line is one JSON string containing
//! a complete source program. A malformed line cannot affect the next run:
//! a line that is not a JSON string, is not UTF-8 text, or is empty gets the
//! `invalid_request` reply, and the stream goes on.
use crate::run::{stack_allowance, with_setup_name};
use crate::{
    BatchArgs, ClockOptions, LimitSettings, Setup, SystemClock, configure_with_clock, parse_setup,
};
use std::io::{self, BufRead, Write};
use verilang_core::Session;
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

/// The session every request of `veri batch` runs in: the setup file (its
/// name, for messages, and its text), then the limit and clock flags, with
/// the system clock if there is one, and the native stack `veri run` allows
/// (`run::stack_allowance`), so it must run on a thread with
/// [`crate::STACK_BYTES`] of stack. The error is the message for standard
/// error, as `veri run` gives it.
pub fn session(
    args: &BatchArgs,
    setup: Option<(&str, &str)>,
    system: Option<SystemClock>,
) -> Result<Session, String> {
    let (name, parsed) = match setup {
        None => (String::new(), Setup::default()),
        Some((name, text)) => (
            name.to_string(),
            parse_setup(text).map_err(|e| format!("{name}: {e}"))?,
        ),
    };
    let clock = ClockOptions {
        flags: args.clock.clone(),
        system,
    };
    let mut session = configure_with_clock(&parsed, &args.limits, &clock)
        .map_err(|e| with_setup_name(&name, e))?;
    session.set_stack_allowance(stack_allowance(&session.limits()));
    Ok(session)
}

/// Processes independent programs with the same host configuration.
/// Each response is flushed before waiting for another request.
pub fn stream(
    input: impl BufRead,
    output: impl Write,
    system: Option<SystemClock>,
) -> io::Result<()> {
    let clock = ClockOptions {
        system,
        ..ClockOptions::default()
    };
    let session = configure_with_clock(&Setup::default(), &LimitSettings::default(), &clock)
        .map_err(io::Error::other)?;
    stream_with(input, output, session)
}

/// [`stream`] in a session already configured, as [`session`] gives it.
/// Each line is read as bytes up to its line feed, so that a line that is
/// not UTF-8 text is one malformed request, not the end of the stream.
pub fn stream_with(
    mut input: impl BufRead,
    mut output: impl Write,
    mut session: Session,
) -> io::Result<()> {
    let mut line = Vec::new();
    loop {
        line.clear();
        if input.read_until(b'\n', &mut line)? == 0 {
            return Ok(());
        }
        if let Some(source) = std::str::from_utf8(&line).ok().and_then(decode) {
            writeln!(output, "{}", session.run(&source).to_json(&source))?;
        } else {
            const INVALID: &str = r#"{"ok":false,"error":{"kind":"invalid_request","message":"expected a JSON string"}}"#;
            writeln!(output, "{INVALID}")?;
        }
        output.flush()?;
    }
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

    #[test]
    fn a_line_that_is_not_utf8_is_one_bad_request() {
        let long = format!("\"answer sum([{}1])\"", "1, ".repeat(99_999));
        let junk = "x".repeat(3_000_000);
        let mut input = b"\"answer 1\"\n\"answer \xff\"\n\n\r\n".to_vec();
        for line in [long.as_str(), junk.as_str(), "\"answer 2\""] {
            input.extend_from_slice(line.as_bytes());
            input.push(b'\n');
        }
        input.extend_from_slice(b"\xc3\"answer 3\"");
        let mut out = Vec::new();
        stream(input.as_slice(), &mut out, None).unwrap();
        let text = String::from_utf8(out).unwrap();
        let lines: Vec<_> = text.lines().collect();
        let keys = [
            "\"1\"",
            "invalid_request",
            "invalid_request",
            "invalid_request",
            "\"100000\"",
            "invalid_request",
            "\"2\"",
            "invalid_request",
        ];
        assert_eq!(lines.len(), keys.len(), "{text}");
        for (line, key) in lines.iter().zip(keys) {
            assert!(line.contains(key), "{key}: {line}");
        }
    }
}
