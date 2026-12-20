//! `veri batch` as a host meets it: the real binary, bytes on standard
//! input, one reply per line on standard output.

use std::io::Write as _;
use std::process::{Command, Stdio};

/// Runs `veri batch` with `args` over `input`: standard output, standard
/// error and the exit code.
fn batch(args: &[&str], input: &[u8]) -> std::io::Result<(String, String, Option<i32>)> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_veri"))
        .arg("batch")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    // A command used wrongly may end before it reads its input.
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(input);
    }
    let out = child.wait_with_output()?;
    Ok((
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code(),
    ))
}

#[test]
fn a_line_that_is_not_utf8_does_not_end_the_stream() -> std::io::Result<()> {
    let (out, err, code) = batch(&[], b"\"answer 1\"\n\"answer \xff\"\n\n\"answer 2\"\n")?;
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!((lines.len(), err.as_str(), code), (4, "", Some(0)), "{out}");
    assert!(lines[0].contains(r#""text": "1""#), "{}", lines[0]);
    assert!(lines[1].contains("invalid_request"), "{}", lines[1]);
    assert!(lines[2].contains("invalid_request"), "{}", lines[2]);
    assert!(lines[3].contains(r#""text": "2""#), "{}", lines[3]);
    Ok(())
}

#[test]
fn flags_apply_to_every_request() -> std::io::Result<()> {
    let input = b"\"answer today()\"\n\"answer sum([i for i in 1..100])\"\n";
    let (out, _, code) = batch(&["--steps", "5", "--no-clock"], input)?;
    assert_eq!(code, Some(0));
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 2, "{out}");
    assert!(lines[0].contains(r#""kind": "no_clock""#), "{}", lines[0]);
    assert!(
        lines[1].contains(r#""kind": "out_of_steps""#),
        "{}",
        lines[1]
    );
    let (out, err, code) = batch(&["--fast"], b"")?;
    assert_eq!(out, "");
    assert!(
        err.starts_with("unknown flag for veri batch: --fast\n"),
        "{err}"
    );
    assert_eq!(code, Some(2));
    let (out, err, code) = batch(&["--setup", "no-such-file.setup"], b"\"answer 1\"\n")?;
    assert_eq!(
        (out.as_str(), err.as_str(), code),
        (
            "",
            "cannot read no-such-file.setup: no such file\n",
            Some(2)
        )
    );
    Ok(())
}
