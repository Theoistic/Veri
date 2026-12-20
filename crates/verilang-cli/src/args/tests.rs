use super::*;
use verilang_core::testkit::{Rng, property};

fn ok(args: &[&str]) -> Command {
    match parse_args(args) {
        Ok(c) => c,
        Err(e) => panic!("{args:?}: {e}"),
    }
}

fn err(args: &[&str]) -> String {
    match parse_args(args) {
        Ok(c) => panic!("{args:?} should fail, gave {c:?}"),
        Err(e) => e.message,
    }
}

fn run_of(args: &[&str]) -> RunArgs {
    match ok(args) {
        Command::Run(r) => r,
        other => panic!("{other:?}"),
    }
}

#[test]
fn no_arguments_is_the_prompt() {
    assert_eq!(ok(&[]), Command::Repl(ClockFlags::default()));
}

#[test]
fn clock_flags() {
    let r = run_of(&["run", "--offset", "5.5", "a.veri"]);
    assert_eq!(r.clock.offset_minutes, Some(330));
    assert_eq!(r.clock.now, None);
    let r = run_of(&["run", "a.veri", "--offset", "-3"]);
    assert_eq!(r.clock.offset_minutes, Some(-180));
    let m = "moment(date(2026, 12, 13), time(14, 30), offset(1))";
    let r = run_of(&["run", "--now", m, "a.veri"]);
    assert_eq!(r.clock.now.as_deref(), Some(m));
    assert_eq!(r.clock.offset_minutes, None);
    assert_eq!(
        err(&["run", "--now", m, "--offset", "1", "a.veri"]),
        "--now and --offset cannot be used together"
    );
    assert_eq!(
        err(&["run", "--offset", "1", "--now", m, "a.veri"]),
        "--now and --offset cannot be used together"
    );
    assert_eq!(
        err(&["run", "--offset", "1", "--offset", "2", "a"]),
        "--offset is given twice"
    );
    assert_eq!(
        err(&["run", "--now", m, "--now", m, "a"]),
        "--now is given twice"
    );
    assert_eq!(err(&["run", "a", "--now"]), "--now needs a moment");
    assert_eq!(
        err(&["run", "a", "--offset"]),
        "--offset needs a number of hours"
    );
    assert_eq!(
        err(&["run", "--offset", "15", "a"]),
        "--offset needs a whole number of minutes from -14 to 14 hours, found 15"
    );
    assert_eq!(
        err(&["run", "--offset", "one", "a"]),
        "--offset needs a number of hours, found one"
    );
    match ok(&["check", "--offset", "1", "a.veri"]) {
        Command::Check(c) => assert_eq!(c.clock.offset_minutes, Some(60)),
        other => panic!("{other:?}"),
    }
    assert_eq!(
        ok(&["--offset", "-14"]),
        Command::Repl(ClockFlags {
            now: None,
            offset_minutes: Some(-840),
            no_clock: false,
        })
    );
    assert_eq!(
        ok(&["--now", m]),
        Command::Repl(ClockFlags {
            now: Some(m.to_string()),
            offset_minutes: None,
            no_clock: false,
        })
    );
    assert_eq!(
        err(&["--offset", "1", "a.veri"]),
        "the interactive prompt takes no file, found a.veri"
    );
}

#[test]
fn run_plain() {
    let r = run_of(&["run", "a.veri"]);
    assert_eq!(r.file, "a.veri");
    assert!(!r.json);
    assert_eq!(r.setup, None);
    assert_eq!(r.limits, LimitSettings::default());
    assert_eq!(r.limits.apply(Limits::DEFAULT), Limits::DEFAULT);
}

#[test]
fn run_every_flag_in_any_order() {
    let r = run_of(&[
        "run",
        "--steps",
        "5000",
        "--json",
        "p.veri",
        "--memory",
        "8",
        "--setup",
        "p.setup",
        "--tool-calls",
        "3",
        "--depth",
        "10",
        "--digits",
        "20",
    ]);
    assert_eq!(r.file, "p.veri");
    assert!(r.json);
    assert_eq!(r.setup.as_deref(), Some("p.setup"));
    let l = r.limits.apply(Limits::DEFAULT);
    assert_eq!(l.steps, 5000);
    assert_eq!(l.memory_bytes, 8 * 1024 * 1024);
    assert_eq!(l.tool_calls, 3);
    assert_eq!(l.depth, 10);
    assert_eq!(l.number_digits, 20);
}

#[test]
fn defaults_are_those_of_output_md() {
    let l = Limits::DEFAULT;
    assert_eq!(l.steps, 1_000_000);
    assert_eq!(l.memory_bytes, 64 * 1024 * 1024);
    assert_eq!(l.tool_calls, 32);
    assert_eq!(l.depth, 10_000);
    assert_eq!(l.number_digits, 100_000);
}

#[test]
fn a_flag_changes_only_its_limit() {
    let r = run_of(&["run", "x", "--depth", "7"]);
    let l = r.limits.apply(Limits::DEFAULT);
    assert_eq!(
        l,
        Limits {
            depth: 7,
            ..Limits::DEFAULT
        }
    );
}

#[test]
fn limit_values() {
    assert_eq!(run_of(&["run", "x", "--steps", "0"]).limits.steps, Some(0));
    assert_eq!(
        run_of(&["run", "x", "--steps", "18446744073709551615"])
            .limits
            .steps,
        Some(u64::MAX)
    );
    assert_eq!(
        err(&["run", "x", "--steps", "18446744073709551616"]),
        "--steps is too large: 18446744073709551616"
    );
    assert_eq!(
        err(&["run", "x", "--depth", "4294967296"]),
        "--depth is too large: 4294967296"
    );
    assert_eq!(
        err(&["run", "x", "--tool-calls", "4294967296"]),
        "--tool-calls is too large: 4294967296"
    );
    assert_eq!(
        err(&["run", "x", "--memory", "17592186044416"]),
        "--memory is too large: 17592186044416"
    );
    assert_eq!(
        run_of(&["run", "x", "--memory", "17592186044415"])
            .limits
            .apply(Limits::DEFAULT)
            .memory_bytes,
        17_592_186_044_415 * 1024 * 1024
    );
    for bad in ["-1", "+1", "1.5", "1e3", "", " 1", "1_000", "abc", "--json"] {
        assert_eq!(
            err(&["run", "x", "--steps", bad]),
            format!("--steps needs a whole number, found {bad}")
        );
    }
    assert_eq!(
        err(&["run", "x", "--steps"]),
        "--steps needs a whole number"
    );
}

#[test]
fn usage_errors() {
    assert_eq!(err(&["walk"]), "unknown command: walk");
    assert_eq!(err(&["--json"]), "unknown flag for veri: --json");
    assert_eq!(err(&["run"]), "veri run needs a file");
    assert_eq!(err(&["run", "--json"]), "veri run needs a file");
    assert!(parse_args(&["run", "-"]).is_ok());
    assert_eq!(
        err(&["run", "a", "b"]),
        "veri run takes one file, found a and b"
    );
    assert_eq!(
        err(&["run", "a", "--fast"]),
        "unknown flag for veri run: --fast"
    );
    assert_eq!(
        err(&["run", "a", "--steps=5"]),
        "unknown flag for veri run: --steps=5"
    );
    assert_eq!(
        err(&["run", "a", "--json", "--json"]),
        "--json is given twice"
    );
    assert_eq!(
        err(&["run", "a", "--steps", "1", "--steps", "2"]),
        "--steps is given twice"
    );
    assert_eq!(err(&["run", "a", "--setup"]), "--setup needs a file");
    assert_eq!(
        err(&["run", "a", "--setup", "--json"]),
        "--setup needs a file"
    );
    assert_eq!(
        err(&["run", "a", "--setup", "s", "--setup", "t"]),
        "--setup is given twice"
    );
    assert_eq!(err(&["check"]), "veri check needs a file");
    assert!(parse_args(&["check", "a", "--json"]).is_ok());
    assert_eq!(
        err(&["check", "a", "--steps", "3"]),
        "unknown flag for veri check: --steps"
    );
    assert!(parse_args(&["check", "-"]).is_ok());
    assert_eq!(
        err(&["check", "a", "b"]),
        "veri check takes one file, found a and b"
    );
    assert_eq!(
        err(&["format"]),
        "veri format needs a file, or - for standard input"
    );
    assert_eq!(
        err(&["format", "--check"]),
        "veri format needs a file, or - for standard input"
    );
    assert_eq!(
        err(&["format", "a", "b"]),
        "veri format takes one file, found a and b"
    );
    assert_eq!(
        err(&["format", "--check", "--check", "a"]),
        "--check is given twice"
    );
    assert_eq!(
        err(&["format", "--json", "a"]),
        "unknown flag for veri format: --json"
    );
    assert_eq!(
        err(&["grammar", "--ebnf", "--textmate"]),
        "--ebnf, --textmate and --model cannot be used together"
    );
    assert_eq!(
        err(&["grammar", "--ebnf", "--ebnf"]),
        "--ebnf is given twice"
    );
    assert_eq!(
        err(&["grammar", "--gbnf"]),
        "unknown flag for veri grammar: --gbnf"
    );
    assert_eq!(
        err(&["grammar", "x"]),
        "veri grammar takes no file, found x"
    );
}

#[test]
fn check_command() {
    assert_eq!(
        ok(&["check", "a.veri"]),
        Command::Check(CheckArgs {
            json: false,
            file: "a.veri".into(),
            setup: None,
            clock: ClockFlags::default(),
        })
    );
    assert_eq!(
        ok(&["check", "--setup", "s", "a.veri"]),
        Command::Check(CheckArgs {
            json: false,
            file: "a.veri".into(),
            setup: Some("s".into()),
            clock: ClockFlags::default(),
        })
    );
}

#[test]
fn format_command() {
    let f = |input, check| Command::Format(FormatArgs { input, check });
    assert_eq!(ok(&["format", "a"]), f(Input::File("a".into()), false));
    assert_eq!(ok(&["format", "-"]), f(Input::Stdin, false));
    assert_eq!(
        ok(&["format", "--check", "a"]),
        f(Input::File("a".into()), true)
    );
    assert_eq!(
        ok(&["format", "a", "--check"]),
        f(Input::File("a".into()), true)
    );
    assert_eq!(ok(&["format", "--check", "-"]), f(Input::Stdin, true));
}

#[test]
fn grammar_command() {
    assert_eq!(ok(&["grammar"]), Command::Grammar(GrammarForm::Gbnf));
    assert_eq!(
        ok(&["grammar", "--ebnf"]),
        Command::Grammar(GrammarForm::Ebnf)
    );
    assert_eq!(
        ok(&["grammar", "--textmate"]),
        Command::Grammar(GrammarForm::TextMate)
    );
    assert_eq!(
        ok(&["grammar", "--model"]),
        Command::Grammar(GrammarForm::Model)
    );
}

#[test]
fn usage_names_every_command_and_flag() {
    for word in [
        "veri run",
        "veri check",
        "veri format",
        "veri grammar",
        "--json",
        "--setup",
        "--steps",
        "--memory",
        "--tool-calls",
        "--depth",
        "--digits",
        "--check",
        "--ebnf",
        "--textmate",
    ] {
        assert!(USAGE.contains(word), "{word}");
    }
}

#[test]
fn random_arguments_never_panic() {
    const WORDS: &[&str] = &[
        "run",
        "check",
        "format",
        "grammar",
        "-",
        "--",
        "--json",
        "--setup",
        "--steps",
        "--memory",
        "--tool-calls",
        "--depth",
        "--digits",
        "--check",
        "--ebnf",
        "--textmate",
        "0",
        "99999999999999999999999",
        "4294967296",
        "a.veri",
        "",
        "é",
        "-x",
    ];
    property("args_never_panic", 0x005e_eda1, 3000, |rng: &mut Rng| {
        let n = rng.index(7);
        let args: Vec<&str> = (0..n).map(|_| *rng.pick(WORDS)).collect();
        // Parsing must return, and a success must name a file where one is needed.
        match parse_args(&args) {
            Ok(Command::Run(r)) if r.file.is_empty() => {
                Err(format!("{args:?}: run without a file"))
            }
            _ => Ok(()),
        }
    });
}

#[test]
fn no_clock_flag() {
    assert!(run_of(&["run", "--no-clock", "a.veri"]).clock.no_clock);
    match ok(&["check", "a.veri", "--no-clock"]) {
        Command::Check(c) => assert!(c.clock.no_clock),
        other => panic!("{other:?}"),
    }
    assert_eq!(
        ok(&["--no-clock"]),
        Command::Repl(ClockFlags {
            no_clock: true,
            ..ClockFlags::default()
        })
    );
    let m = "moment(date(2026, 12, 13), time(14, 30), offset(1))";
    for args in [
        &["run", "--no-clock", "--offset", "1", "a"][..],
        &["run", "--offset", "1", "--no-clock", "a"][..],
        &["run", "--now", m, "--no-clock", "a"][..],
        &["--no-clock", "--now", m][..],
    ] {
        assert_eq!(
            err(args),
            "--no-clock cannot be used with --now or --offset",
            "{args:?}"
        );
    }
    assert_eq!(
        err(&["run", "--no-clock", "--no-clock", "a"]),
        "--no-clock is given twice"
    );
}

#[test]
fn batch_takes_the_run_flags() {
    assert_eq!(ok(&["batch"]), Command::Batch(BatchArgs::default()));
    let Command::Batch(b) = ok(&[
        "batch",
        "--steps",
        "5",
        "--memory",
        "8",
        "--tool-calls",
        "2",
        "--depth",
        "9",
        "--digits",
        "40",
        "--setup",
        "s.setup",
        "--offset",
        "1",
    ]) else {
        panic!("not batch");
    };
    assert_eq!(b.setup.as_deref(), Some("s.setup"));
    assert_eq!(b.clock.offset_minutes, Some(60));
    assert_eq!(
        b.limits,
        LimitSettings {
            steps: Some(5),
            memory_mib: Some(8),
            tool_calls: Some(2),
            depth: Some(9),
            digits: Some(40),
        }
    );
    let Command::Batch(b) = ok(&["batch", "--no-clock"]) else {
        panic!("not batch");
    };
    assert!(b.clock.no_clock);
    assert_eq!(
        err(&["batch", "--json"]),
        "unknown flag for veri batch: --json"
    );
    assert_eq!(
        err(&["batch", "--fast"]),
        "unknown flag for veri batch: --fast"
    );
    assert_eq!(
        err(&["batch", "a.veri"]),
        "veri batch takes no file, found a.veri"
    );
    assert_eq!(
        err(&["batch", "--steps", "x"]),
        "--steps needs a whole number, found x"
    );
    assert_eq!(err(&["batch", "--steps"]), "--steps needs a whole number");
    assert_eq!(
        err(&["batch", "--depth", "1", "--depth", "2"]),
        "--depth is given twice"
    );
}
