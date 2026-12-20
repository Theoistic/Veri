//! `veri` end to end, in process: the command line and the files in,
//! standard output, standard error and the exit code out. No process is
//! started; files come from a table.

use std::collections::BTreeMap;

use verilang_cli::{
    ClockFlags, ClockOptions, Exit, GrammarForm, Io, LimitSettings, Output, SystemClock, USAGE,
    execute, grammar_text, limits, parse_setup, repl, repl_with_stack, run_program,
    run_program_with_clock,
};
use verilang_core::budget::Limits;

/// The files and standard input of a test, and what the command wrote.
/// No test reads the system clock: `clock` is a fixed stand-in, or none.
#[derive(Default)]
struct FakeIo {
    files: BTreeMap<String, String>,
    stdin: Option<String>,
    written: Vec<(String, String)>,
    clock: Option<SystemClock>,
}

impl Io for FakeIo {
    fn read_file(&mut self, path: &str) -> Result<String, String> {
        self.files
            .get(path)
            .cloned()
            .ok_or_else(|| "no such file".to_string())
    }

    fn write_file(&mut self, path: &str, text: &str) -> Result<(), String> {
        if path.starts_with("readonly") {
            return Err("permission denied".to_string());
        }
        self.written.push((path.to_string(), text.to_string()));
        self.files.insert(path.to_string(), text.to_string());
        Ok(())
    }

    fn read_stdin(&mut self) -> Result<String, String> {
        self.stdin
            .clone()
            .ok_or_else(|| "not UTF-8 text".to_string())
    }

    fn system_clock(&self) -> Option<SystemClock> {
        self.clock
    }
}

fn fake(files: &[(&str, &str)], stdin: Option<&str>) -> FakeIo {
    FakeIo {
        files: files
            .iter()
            .map(|(n, t)| (n.to_string(), t.to_string()))
            .collect(),
        stdin: stdin.map(str::to_string),
        written: Vec::new(),
        clock: None,
    }
}

/// Runs a command line over the files given as (name, text).
fn veri(args: &[&str], files: &[(&str, &str)]) -> Output {
    execute(args, &mut fake(files, Some("")))
}

/// Runs a command line with standard input, and gives what it wrote too.
fn veri_io(args: &[&str], files: &[(&str, &str)], stdin: Option<&str>) -> (Output, FakeIo) {
    let mut io = fake(files, stdin);
    let out = execute(args, &mut io);
    (out, io)
}

fn expect(out: &Output, stdout: &str, stderr: &str, exit: Exit) {
    assert_eq!(
        (out.stdout.as_str(), out.stderr.as_str(), out.exit),
        (stdout, stderr, exit)
    );
}

#[test]
fn a_program_that_runs() {
    let out = veri(&["run", "p.veri"], &[("p.veri", "answer 1 + 2\n")]);
    expect(&out, "answer: 3\nevidence: computed\n", "", Exit::Success);
}

#[test]
fn a_false_check_is_not_an_error() {
    let out = veri(&["run", "p.veri"], &[("p.veri", "check 1 + 1 = 3\n")]);
    expect(
        &out,
        "check 1: false   2 = 3\nevidence: computed\n",
        "",
        Exit::Success,
    );
}

#[test]
fn an_error_in_the_program() {
    let program = "let paid = 3 * 9\nanswer 30 - paied\n";
    let out = veri(&["run", "p.veri"], &[("p.veri", program)]);
    expect(
        &out,
        "error at line 2, column 13\n  unknown name: paied\n  did you mean: paid\n",
        "",
        Exit::Failure,
    );
}

#[test]
fn an_error_while_running() {
    let out = veri(&["run", "p.veri"], &[("p.veri", "answer 1 / 0\n")]);
    expect(
        &out,
        "error at line 1, column 10\n  division by zero\n",
        "",
        Exit::Failure,
    );
}

/// The interpreter's thread has a 1 GiB stack and a run may use all but
/// 16 MiB of it: a depth limit beyond what that holds ends in
/// `too_deep_calls`, never in a stack overflow (guide section 3.2). The
/// same through a setup file.
#[test]
fn a_huge_depth_limit_is_an_error_not_a_crash() {
    // One level per body may reach the depth limit itself, which gives the
    // count's message; twenty levels per body use up the stack allowance
    // first, which gives the guard's. Where the guard stops depends on the
    // build's frame sizes, so the first may give either message, and the
    // place is not compared.
    let one = "define f(n: Int) gives Int = 1 + f(n + 1)\nanswer f(0)\n".to_string();
    let twenty = format!(
        "define f(n: Int) gives Int = {}f(n + 1){}\nanswer f(0)\n",
        "(1 + ".repeat(20),
        ")".repeat(20)
    );
    for (program, counted) in [(one, true), (twenty, false)] {
        let by_flags = veri(
            &[
                "run",
                "--depth",
                "1000000",
                "--steps",
                "100000000",
                "p.veri",
            ],
            &[("p.veri", &program)],
        );
        let by_setup = veri(
            &["run", "--setup", "s.setup", "p.veri"],
            &[
                ("p.veri", &program),
                ("s.setup", "depth 1000000\nsteps 100000000\n"),
            ],
        );
        for out in [by_flags, by_setup] {
            let by_guard = out
                .stdout
                .ends_with("\n  calls nested deeper than the stack allows\n");
            let by_count = out
                .stdout
                .ends_with("\n  calls nested deeper than 1000000\n");
            assert!(
                out.stdout.starts_with("error at line 1, column ")
                    && (by_guard || (counted && by_count)),
                "{program}{out:?}"
            );
            assert_eq!(out.exit, Exit::Failure);
        }
    }
}

/// Separating consecutive minus signs must not add nesting levels.
#[test]
fn format_keeps_a_program_within_the_nesting_limit() {
    let program = format!("answer {}1\n", "- ".repeat(101));
    let ran = veri(&["run", "p.veri"], &[("p.veri", &program)]);
    expect(&ran, "answer: -1\nevidence: computed\n", "", Exit::Success);
    let canonical = verilang_cli::format_text(&program).expect("formats");
    let again = veri(&["run", "p.veri"], &[("p.veri", &canonical)]);
    expect(
        &again,
        "answer: -1\nevidence: computed\n",
        "",
        Exit::Success,
    );
}

#[test]
fn json_form() {
    let out = veri(
        &["run", "--json", "p.veri"],
        &[("p.veri", "check 2 > 1\nanswer 3\n")],
    );
    assert_eq!(out.exit, Exit::Success);
    assert!(out.stderr.is_empty());
    assert!(out.stdout.ends_with("}\n") && out.stdout.matches('\n').count() == 1);
    assert!(out.stdout.starts_with(
        r#"{"ok": true, "answer": {"text": "3", "value": {"type": "number", "num": "3", "den": "1"}}, "checks": [{"n": 1, "result": "true", "detail": "2 > 1", "line": 1}], "proves": [], "evidence": {"kind": "computed", "text": "computed", "tools": []}, "tool_log": [], "clock": null, "steps_used": "#
    ), "{}", out.stdout);
    assert!(
        out.stdout.ends_with(", \"error\": null}\n"),
        "{}",
        out.stdout
    );
}

#[test]
fn json_form_of_an_error() {
    let out = veri(
        &["run", "p.veri", "--json"],
        &[("p.veri", "answer 30 - paied\n")],
    );
    expect(
        &out,
        "{\"ok\": false, \"answer\": null, \"checks\": [], \"proves\": [], \"evidence\": {\"kind\": \"unknown\", \"text\": \"unknown\", \"tools\": []}, \"tool_log\": [], \"clock\": null, \"steps_used\": 0, \"error\": {\"kind\": \"unknown_name\", \"line\": 1, \"column\": 13, \"message\": \"unknown name: paied\", \"hint\": null}}\n",
        "",
        Exit::Failure,
    );
}

#[test]
fn a_missing_file() {
    let out = veri(&["run", "nope.veri"], &[]);
    expect(
        &out,
        "",
        "cannot read nope.veri: no such file\n",
        Exit::UsedWrongly,
    );
    let out = veri(
        &["run", "--setup", "nope.setup", "p.veri"],
        &[("p.veri", "answer 1\n")],
    );
    expect(
        &out,
        "",
        "cannot read nope.setup: no such file\n",
        Exit::UsedWrongly,
    );
}

#[test]
fn a_bad_flag() {
    let out = veri(&["run", "--fast", "p.veri"], &[("p.veri", "answer 1\n")]);
    expect(
        &out,
        "",
        &format!("unknown flag for veri run: --fast\n{USAGE}\n"),
        Exit::UsedWrongly,
    );
    let out = veri(&["run", "--steps", "many", "p.veri"], &[]);
    expect(
        &out,
        "",
        &format!("--steps needs a whole number, found many\n{USAGE}\n"),
        Exit::UsedWrongly,
    );
}

#[test]
fn a_bad_setup_file() {
    let out = veri(
        &["run", "--setup", "bad.setup", "p.veri"],
        &[("p.veri", "answer 1\n"), ("bad.setup", "steps many\n")],
    );
    expect(
        &out,
        "",
        "bad.setup: line 1: steps needs a whole number, found many\n",
        Exit::UsedWrongly,
    );
    let out = veri(
        &["run", "--setup", "bad.setup", "p.veri"],
        &[
            ("p.veri", "answer 1\n"),
            ("bad.setup", "tool sum(x: Number) gives Number\n"),
        ],
    );
    assert_eq!(out.exit, Exit::UsedWrongly);
    assert!(out.stdout.is_empty());
    assert!(
        out.stderr
            .starts_with("bad.setup: line 1: in the tool signature: sum is a library function"),
        "{}",
        out.stderr
    );
}

#[test]
fn setup_limits_and_flags() {
    let program = "define up(n: Int) gives Int = up(n + 1)\n\nanswer up(0)\n";
    let out = veri(
        &["run", "--setup", "s.setup", "p.veri"],
        &[("p.veri", program), ("s.setup", "steps 100\n")],
    );
    expect(
        &out,
        "error\n  step budget used up after 100 steps\n",
        "",
        Exit::Failure,
    );
    let out = veri(
        &["run", "--setup", "s.setup", "--steps", "50", "p.veri"],
        &[("p.veri", program), ("s.setup", "steps 100\n")],
    );
    expect(
        &out,
        "error\n  step budget used up after 50 steps\n",
        "",
        Exit::Failure,
    );
}

#[test]
fn limits_come_from_defaults_then_setup_then_flags() {
    let setup = parse_setup("steps 100\nmemory 8\nwithout math\n").expect("parses");
    let flags = LimitSettings {
        steps: Some(7),
        depth: Some(9),
        ..LimitSettings::default()
    };
    let l = limits(&setup, &flags);
    assert_eq!(l.steps, 7);
    assert_eq!(l.memory_bytes, 8 * 1024 * 1024);
    assert_eq!(l.depth, 9);
    assert_eq!(l.tool_calls, Limits::DEFAULT.tool_calls);
    assert_eq!(l.number_digits, Limits::DEFAULT.number_digits);
}

#[test]
fn canned_tool_results() {
    let setup = "tool price(item: Text) gives Number\n  \"bolt\" -> 2.5\n  \"nut\" -> 0.25\n";
    let out = veri(
        &["run", "--setup", "s.setup", "p.veri"],
        &[("p.veri", "answer price(\"bolt\")\n"), ("s.setup", setup)],
    );
    expect(
        &out,
        "answer: 2.5\nevidence: observed, from price (1 call)\n",
        "",
        Exit::Success,
    );
    let out = veri(
        &["run", "--setup", "s.setup", "p.veri"],
        &[("p.veri", "answer price(\"screw\")\n"), ("s.setup", setup)],
    );
    expect(
        &out,
        "error at line 1, column 8\n  tool price failed: no result given for \"screw\"\n",
        "",
        Exit::Failure,
    );
}

#[test]
fn an_unknown_command() {
    let out = veri(&["frobnicate"], &[]);
    expect(
        &out,
        "",
        &format!("unknown command: frobnicate\n{USAGE}\n"),
        Exit::UsedWrongly,
    );
}

// -- veri check ----------------------------------------------------------------

#[test]
fn check_ok() {
    let out = veri(&["check", "p.veri"], &[("p.veri", "answer 1 / 0\n")]);
    // Division by zero is found when the program runs, not when it is read.
    expect(&out, "ok\n", "", Exit::Success);
    let out = veri(&["check", "p.veri"], &[("p.veri", "check 1 + 1 = 3\n")]);
    expect(&out, "ok\n", "", Exit::Success);
}

#[test]
fn check_finds_the_same_error_as_run() {
    let program = "let paid = 3 * 9\nanswer 30 - paied\n";
    let files = [("p.veri", program)];
    let checked = veri(&["check", "p.veri"], &files);
    let ran = veri(&["run", "p.veri"], &files);
    expect(
        &checked,
        "error at line 2, column 13\n  unknown name: paied\n  did you mean: paid\n",
        "",
        Exit::Failure,
    );
    assert_eq!(checked, ran);
    let out = veri(&["check", "p.veri"], &[("p.veri", "answer 1 +\n")]);
    expect(
        &out,
        "error at line 2, column 1\n  expected an expression, found the end of the program\n",
        "",
        Exit::Failure,
    );
}

#[test]
fn check_with_a_setup_file() {
    let program = "tool price(item: Text) gives Number\nanswer price(\"bolt\")\n";
    let setup = "tool price(item: Text) gives Number\n  \"bolt\" -> 2.5\n";
    let out = veri(
        &["check", "--setup", "s.setup", "p.veri"],
        &[("p.veri", program), ("s.setup", setup)],
    );
    expect(&out, "ok\n", "", Exit::Success);
    let out = veri(&["check", "p.veri"], &[("p.veri", program)]);
    assert_eq!(out.exit, Exit::Failure);
    assert!(
        out.stdout
            .contains("tool price is not provided by the host"),
        "{}",
        out.stdout
    );
    let out = veri(
        &["check", "--setup", "bad.setup", "p.veri"],
        &[("p.veri", program), ("bad.setup", "steps many\n")],
    );
    expect(
        &out,
        "",
        "bad.setup: line 1: steps needs a whole number, found many\n",
        Exit::UsedWrongly,
    );
}

#[test]
fn check_used_wrongly() {
    let out = veri(&["check", "nope.veri"], &[]);
    expect(
        &out,
        "",
        "cannot read nope.veri: no such file\n",
        Exit::UsedWrongly,
    );
    let out = veri(&["check"], &[]);
    expect(
        &out,
        "",
        &format!("veri check needs a file\n{USAGE}\n"),
        Exit::UsedWrongly,
    );
    let (out, _) = veri_io(&["check", "--json", "-"], &[], Some("answer 1"));
    expect(&out, "{\"ok\": true, \"error\": null}\n", "", Exit::Success);
    let (out, _) = veri_io(&["check", "--json", "-"], &[], Some("answer badname"));
    assert_eq!(out.exit, Exit::Failure);
    assert!(out.stdout.contains(r#""kind": "unknown_name""#));
    let (out, _) = veri_io(&["run", "-"], &[], Some("answer 2 + 3"));
    expect(&out, "answer: 5\nevidence: computed\n", "", Exit::Success);
}

// -- The clock --------------------------------------------------------------------

/// A stand-in for the system clock: 2026-12-13 21:15:00 UTC.
fn fixed_clock() -> i64 {
    1_797_196_500
}

/// Runs a command line with the stand-in system clock.
fn veri_with_clock(args: &[&str], files: &[(&str, &str)]) -> Output {
    let mut io = fake(files, Some(""));
    io.clock = Some(fixed_clock);
    execute(args, &mut io)
}

const MOMENT: &str = "moment(date(2026, 12, 13), time(14, 30), offset(1))";
const FILM: &str = "let start = now()\nanswer date(start + 2 h) = date(start)\n";

#[test]
fn without_a_clock_run_and_check_give_no_clock() {
    let error = "error at line 1, column 8\n  today needs a clock, and the host gives none\n  write the date or time from the question into the program\n";
    let files = [("p.veri", "answer today()\n")];
    expect(&veri(&["run", "p.veri"], &files), error, "", Exit::Failure);
    expect(
        &veri(&["check", "p.veri"], &files),
        error,
        "",
        Exit::Failure,
    );
    // The clock flags without a system clock give a clock only with --now.
    let out = veri(&["run", "--offset", "1", "p.veri"], &files);
    expect(&out, error, "", Exit::Failure);
    let out = veri(&["check", "--now", MOMENT, "p.veri"], &files);
    expect(&out, "ok\n", "", Exit::Success);
}

#[test]
fn the_system_clock_at_an_offset() {
    let files = [("p.veri", "answer now()\n")];
    let out = veri_with_clock(&["run", "p.veri"], &files);
    expect(
        &out,
        "answer: moment(date(2026, 12, 13), time(21, 15), offset(0))\nevidence: observed, from the clock\n",
        "",
        Exit::Success,
    );
    let out = veri_with_clock(&["run", "--offset", "1", "p.veri"], &files);
    expect(
        &out,
        "answer: moment(date(2026, 12, 13), time(22, 15), offset(1))\nevidence: observed, from the clock\n",
        "",
        Exit::Success,
    );
    let out = veri_with_clock(&["run", "--offset", "5.5", "p.veri"], &files);
    expect(
        &out,
        "answer: moment(date(2026, 12, 14), time(2, 45), offset(5.5))\nevidence: observed, from the clock\n",
        "",
        Exit::Success,
    );
    // The owner's question: at 22:15 a 2 hour film ends after midnight, at
    // 21:15 before it.
    let film = [("p.veri", FILM)];
    let out = veri_with_clock(&["run", "--offset", "1", "p.veri"], &film);
    expect(
        &out,
        "answer: false\nevidence: observed, from the clock\n",
        "",
        Exit::Success,
    );
    let out = veri_with_clock(&["run", "p.veri"], &film);
    expect(
        &out,
        "answer: true\nevidence: observed, from the clock\n",
        "",
        Exit::Success,
    );
    let out = veri_with_clock(&["check", "--offset", "-3", "p.veri"], &film);
    expect(&out, "ok\n", "", Exit::Success);
}

#[test]
fn now_fixes_the_clock() {
    let files = [("p.veri", "answer (day: today(), moment: now())\n")];
    let out = veri_with_clock(&["run", "--now", MOMENT, "p.veri"], &files);
    expect(
        &out,
        &format!(
            "answer: (day: date(2026, 12, 13), moment: {MOMENT})\nevidence: observed, from the clock\n"
        ),
        "",
        Exit::Success,
    );
    let out = veri_with_clock(&["run", "--now", MOMENT, "--offset", "1", "p.veri"], &files);
    expect(
        &out,
        "",
        &format!("--now and --offset cannot be used together\n{USAGE}\n"),
        Exit::UsedWrongly,
    );
    let out = veri_with_clock(&["run", "--now", "date(2026, 12, 13)", "p.veri"], &files);
    expect(
        &out,
        "",
        "--now needs a moment, found date(2026, 12, 13)\n",
        Exit::UsedWrongly,
    );
    let out = veri_with_clock(&["run", "--now", "moment(", "p.veri"], &files);
    assert_eq!(out.exit, Exit::UsedWrongly);
    assert!(out.stdout.is_empty());
    assert!(
        out.stderr
            .starts_with("--now needs a moment, found moment(: "),
        "{}",
        out.stderr
    );
    let out = veri_with_clock(
        &[
            "run",
            "--now",
            "moment(date(2026, 12, 13), time(14, 30, 0.5), offset(1))",
            "p.veri",
        ],
        &files,
    );
    expect(
        &out,
        "",
        "--now needs a moment, found moment(date(2026, 12, 13), time(14, 30, 0.5), offset(1)): the moment must be a whole second\n",
        Exit::UsedWrongly,
    );
    let out = veri_with_clock(&["check", "--now", "1", "p.veri"], &files);
    expect(
        &out,
        "",
        "--now needs a moment, found 1\n",
        Exit::UsedWrongly,
    );
}

#[test]
fn a_setup_now_line() {
    let setup = format!("now {MOMENT}\n");
    let files = [("p.veri", "answer now()\n"), ("s.setup", setup.as_str())];
    let shown = format!("answer: {MOMENT}\nevidence: observed, from the clock\n");
    // The setup line wins over the system clock, with or without one.
    expect(
        &veri(&["run", "--setup", "s.setup", "p.veri"], &files),
        &shown,
        "",
        Exit::Success,
    );
    let out = veri_with_clock(&["run", "--setup", "s.setup", "p.veri"], &files);
    expect(&out, &shown, "", Exit::Success);
    expect(
        &veri(&["check", "--setup", "s.setup", "p.veri"], &files),
        "ok\n",
        "",
        Exit::Success,
    );
    // Either flag replaces it.
    let out = veri_with_clock(
        &["run", "--setup", "s.setup", "--offset", "1", "p.veri"],
        &files,
    );
    expect(
        &out,
        "answer: moment(date(2026, 12, 13), time(22, 15), offset(1))\nevidence: observed, from the clock\n",
        "",
        Exit::Success,
    );
    let later = "moment(date(2027, 1, 1), time(0, 0), offset(0))";
    let out = veri(
        &["run", "--setup", "s.setup", "--now", later, "p.veri"],
        &files,
    );
    expect(
        &out,
        &format!("answer: {later}\nevidence: observed, from the clock\n"),
        "",
        Exit::Success,
    );
    // Two now lines, and one that is not a moment.
    let two = format!("now {MOMENT}\nnow {MOMENT}\n");
    let out = veri(
        &["run", "--setup", "s.setup", "p.veri"],
        &[("p.veri", "answer 1\n"), ("s.setup", &two)],
    );
    expect(
        &out,
        "",
        "s.setup: line 2: now is given twice, first at line 1\n",
        Exit::UsedWrongly,
    );
    let out = veri(
        &["run", "--setup", "s.setup", "p.veri"],
        &[
            ("p.veri", "answer 1\n"),
            ("s.setup", "steps 9\nnow time(1, 2)\n"),
        ],
    );
    expect(
        &out,
        "",
        "s.setup: line 2: now needs a moment, found time(1, 2)\n",
        Exit::UsedWrongly,
    );
}

#[test]
fn the_json_form_carries_the_clock() {
    let setup = format!("now {MOMENT}\n");
    let out = run_program(
        "answer today()\n",
        Some(("s.setup", &setup)),
        &LimitSettings::default(),
        true,
    );
    assert_eq!(out.exit, Exit::Success);
    assert!(
        out.stdout.contains(r#""evidence": {"kind": "observed", "text": "observed, from the clock", "tools": []}, "tool_log": [], "clock": {"type": "moment", "date": {"type": "date", "year": 2026, "month": 12, "day": 13}, "time": {"type": "time", "hour": 14, "minute": 30, "second": {"type": "number", "num": "0", "den": "1"}}, "offset": {"type": "offset", "minutes": 60}}, "steps_used""#),
        "{}",
        out.stdout
    );
    let out = run_program(
        "answer 1\n",
        Some(("s.setup", &setup)),
        &LimitSettings::default(),
        true,
    );
    assert!(
        out.stdout
            .contains(r#""tool_log": [], "clock": null, "steps_used""#),
        "{}",
        out.stdout
    );
    let clock = ClockOptions {
        flags: ClockFlags::default(),
        system: Some(fixed_clock),
    };
    let out = run_program_with_clock(
        "answer now()\n",
        None,
        &LimitSettings::default(),
        true,
        &clock,
    );
    assert!(out.stdout.contains(r#""clock": {"type": "moment", "date": {"type": "date", "year": 2026, "month": 12, "day": 13}, "time": {"type": "time", "hour": 21, "minute": 15"#), "{}", out.stdout);
}

#[test]
fn the_prompt_reads_the_clock() {
    let mut out = Vec::new();
    let clock = ClockOptions {
        flags: ClockFlags {
            now: None,
            offset_minutes: Some(60),
            no_clock: false,
        },
        system: Some(fixed_clock),
    };
    repl_with_stack("answer now()\n".as_bytes(), &mut out, false, None, &clock).expect("runs");
    assert_eq!(
        String::from_utf8_lossy(&out),
        "answer: moment(date(2026, 12, 13), time(22, 15), offset(1))\nevidence: observed, from the clock\n"
    );
    let (out, _) = {
        let mut io = fake(&[], Some("answer today()\n"));
        io.clock = Some(fixed_clock);
        let out = execute(&["--now", MOMENT], &mut io);
        (out, io)
    };
    expect(
        &out,
        "answer: date(2026, 12, 13)\nevidence: observed, from the clock\n",
        "",
        Exit::Success,
    );
    // Without a clock the prompt shows no_clock and keeps nothing.
    let mut out = Vec::new();
    repl("answer today()\n".as_bytes(), &mut out, false).expect("runs");
    assert!(
        String::from_utf8_lossy(&out).contains("today needs a clock, and the host gives none"),
        "{}",
        String::from_utf8_lossy(&out)
    );
}

// -- veri format -----------------------------------------------------------------

const MESSY: &str = "let   x=3\n\n\n-- a comment\nanswer x*2   -- trailing\n";
const TIDY: &str = "let x = 3\n\n-- a comment\nanswer x * 2  -- trailing\n";

#[test]
fn format_rewrites_the_file() {
    let (out, io) = veri_io(&["format", "p.veri"], &[("p.veri", MESSY)], None);
    expect(&out, "", "", Exit::Success);
    assert_eq!(io.written, [("p.veri".to_string(), TIDY.to_string())]);
    // A canonical file is not written again.
    let (out, io) = veri_io(&["format", "p.veri"], &[("p.veri", TIDY)], None);
    expect(&out, "", "", Exit::Success);
    assert!(io.written.is_empty());
}

#[test]
fn format_standard_input() {
    let (out, io) = veri_io(&["format", "-"], &[], Some(MESSY));
    expect(&out, TIDY, "", Exit::Success);
    assert!(io.written.is_empty());
    let (out, _) = veri_io(&["format", "-"], &[], Some(""));
    expect(&out, "", "", Exit::Success);
    let (out, _) = veri_io(&["format", "-"], &[], None);
    expect(
        &out,
        "",
        "cannot read standard input: not UTF-8 text\n",
        Exit::UsedWrongly,
    );
}

#[test]
fn format_check() {
    let (out, io) = veri_io(&["format", "--check", "p.veri"], &[("p.veri", MESSY)], None);
    expect(&out, "", "", Exit::Failure);
    assert!(io.written.is_empty());
    let (out, _) = veri_io(&["format", "p.veri", "--check"], &[("p.veri", TIDY)], None);
    expect(&out, "", "", Exit::Success);
    let (out, _) = veri_io(&["format", "--check", "-"], &[], Some(TIDY));
    expect(&out, "", "", Exit::Success);
    // Carriage returns are not part of the canonical layout.
    let crlf = TIDY.replace('\n', "\r\n");
    let (out, _) = veri_io(&["format", "--check", "-"], &[], Some(&crlf));
    expect(&out, "", "", Exit::Failure);
}

#[test]
fn format_a_program_that_does_not_parse() {
    let bad = "answer 1 +\n";
    let error =
        "error at line 2, column 1\n  expected an expression, found the end of the program\n";
    let (out, io) = veri_io(&["format", "p.veri"], &[("p.veri", bad)], None);
    expect(&out, error, "", Exit::Failure);
    assert!(io.written.is_empty(), "the file is left unchanged");
    let (out, _) = veri_io(&["format", "-"], &[], Some(bad));
    expect(&out, error, "", Exit::Failure);
    let (out, _) = veri_io(&["format", "--check", "p.veri"], &[("p.veri", bad)], None);
    expect(&out, error, "", Exit::Failure);
    // A unit the program declares is read; one a host declares is not.
    let (out, _) = veri_io(
        &["format", "-"],
        &[],
        Some("unit apple\nanswer 3   apple\n"),
    );
    expect(&out, "unit apple\nanswer 3 apple\n", "", Exit::Success);
}

#[test]
fn format_used_wrongly() {
    let out = veri(&["format"], &[]);
    expect(
        &out,
        "",
        &format!("veri format needs a file, or - for standard input\n{USAGE}\n"),
        Exit::UsedWrongly,
    );
    let out = veri(&["format", "--check", "--check", "p.veri"], &[]);
    expect(
        &out,
        "",
        &format!("--check is given twice\n{USAGE}\n"),
        Exit::UsedWrongly,
    );
    let out = veri(&["format", "a.veri", "b.veri"], &[]);
    expect(
        &out,
        "",
        &format!("veri format takes one file, found a.veri and b.veri\n{USAGE}\n"),
        Exit::UsedWrongly,
    );
    let out = veri(&["format", "nope.veri"], &[]);
    expect(
        &out,
        "",
        "cannot read nope.veri: no such file\n",
        Exit::UsedWrongly,
    );
    let (out, _) = veri_io(
        &["format", "readonly.veri"],
        &[("readonly.veri", MESSY)],
        None,
    );
    expect(
        &out,
        "",
        "cannot write readonly.veri: permission denied\n",
        Exit::UsedWrongly,
    );
}

// -- veri grammar ----------------------------------------------------------------

#[test]
fn grammar_forms() {
    let out = veri(&["grammar"], &[]);
    assert_eq!(out.exit, Exit::Success);
    assert!(out.stderr.is_empty());
    assert_eq!(out.stdout, grammar_text(GrammarForm::Gbnf));
    assert!(out.stdout.starts_with("# "));
    assert!(out.stdout.contains("\nroot ::= "));
    let out = veri(&["grammar", "--ebnf"], &[]);
    assert_eq!(out.stdout, grammar_text(GrammarForm::Ebnf));
    assert!(out.stdout.starts_with("/* "));
    assert!(out.stdout.contains("\nprogram ::= statement*\n"));
    let out = veri(&["grammar", "--textmate"], &[]);
    assert_eq!(out.stdout, grammar_text(GrammarForm::TextMate));
    assert!(out.stdout.starts_with("{\n  \"name\": \"Veri\""));
    let out = veri(&["grammar", "--model"], &[]);
    assert_eq!(out.stdout, grammar_text(GrammarForm::Model));
    assert!(out.stdout.contains("\nroot ::= ") && out.stdout.contains("\"answer \""));
    // The built-in units are listed.
    for form in [GrammarForm::Gbnf, GrammarForm::Ebnf, GrammarForm::TextMate] {
        let text = grammar_text(form);
        assert!(
            text.contains("kilometre") && text.contains("USD"),
            "{form:?}"
        );
    }
}

#[test]
fn grammar_used_wrongly() {
    let out = veri(&["grammar", "--ebnf", "--textmate"], &[]);
    expect(
        &out,
        "",
        &format!("--ebnf, --textmate and --model cannot be used together\n{USAGE}\n"),
        Exit::UsedWrongly,
    );
    let out = veri(&["grammar", "--gbnf"], &[]);
    expect(
        &out,
        "",
        &format!("unknown flag for veri grammar: --gbnf\n{USAGE}\n"),
        Exit::UsedWrongly,
    );
    let out = veri(&["grammar", "p.veri"], &[]);
    expect(
        &out,
        "",
        &format!("veri grammar takes no file, found p.veri\n{USAGE}\n"),
        Exit::UsedWrongly,
    );
}

// -- The interactive prompt ----------------------------------------------------------

/// The prompt over scripted lines, without prompts.
fn prompt(lines: &str) -> String {
    let mut out = Vec::new();
    if let Err(e) = repl(lines.as_bytes(), &mut out, false) {
        panic!("the prompt failed: {e}");
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[test]
fn prompt_keeps_the_text_and_runs_it_again() {
    let out = prompt("let a = 3\ncheck a = 3\nanswer a * 2\n");
    assert_eq!(
        out,
        "check 1: true    3 = 3\nevidence: computed\n\
         check 1: true    3 = 3\nanswer: 6\nevidence: computed\n"
    );
}

#[test]
fn prompt_drops_a_line_with_an_error() {
    let out = prompt("let a = 3\nanswer b\nanswer a\n");
    assert_eq!(
        out,
        "error at line 2, column 8\n  unknown name: b\n  did you mean: a\n\
         answer: 3\nevidence: computed\n"
    );
    let out = prompt("answer 1 / 0\nanswer 2\n");
    assert_eq!(
        out,
        "error at line 1, column 10\n  division by zero\nanswer: 2\nevidence: computed\n"
    );
}

#[test]
fn prompt_continues_a_statement_over_lines() {
    let out = prompt("answer count c in \"strawberry\" where\n  c = \"r\"\n");
    assert_eq!(out, "answer: 3\nevidence: computed\n");
    // A `count` with no `where` is whole: it runs, and a `where` on the next
    // line runs the text again.
    let out = prompt("answer count c in \"strawberry\"\n  where c = \"r\"\n");
    assert_eq!(
        out,
        "answer: 10\nevidence: computed\nanswer: 3\nevidence: computed\n"
    );
    let out = prompt("answer max(1,\n2)\n");
    assert_eq!(out, "answer: 2\nevidence: computed\n");
    // An empty line ends the wait and shows why the text does not read.
    let out = prompt("answer 1 +\n\nanswer 2\n");
    assert_eq!(
        out,
        "error at line 2, column 1\n  expected an expression, found the end of the program\n\
         answer: 2\nevidence: computed\n"
    );
    // So does the end of the input.
    let out = prompt("answer (1");
    assert_eq!(
        out,
        "error at line 1, column 8\n  ( opened here is never closed\n"
    );
}

#[test]
fn prompt_blank_lines_and_nothing_to_report() {
    assert_eq!(prompt(""), "");
    assert_eq!(prompt("\n\n   \n"), "");
    assert_eq!(prompt("let a = 1\n-- a comment\n"), "");
}

#[test]
fn prompt_shows_prompts() {
    let mut out = Vec::new();
    repl("answer (1\n+ 1)\n".as_bytes(), &mut out, true).expect("runs");
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "> . answer: 2\nevidence: computed\n> "
    );
}

#[test]
fn prompt_through_the_command_line() {
    let (out, _) = veri_io(&[], &[], Some("let a = 2\nanswer a\n"));
    expect(&out, "answer: 2\nevidence: computed\n", "", Exit::Success);
    let (out, _) = veri_io(&[], &[], None);
    expect(
        &out,
        "",
        "cannot read standard input: not UTF-8 text\n",
        Exit::UsedWrongly,
    );
}

#[test]
fn host_protocol() {
    expect(
        &veri(&["--version"], &[]),
        &format!("veri {}\n", env!("CARGO_PKG_VERSION")),
        "",
        Exit::Success,
    );
    assert!(veri(&["--help"], &[]).stdout.contains("veri batch"));
    let capabilities = veri(&["capabilities"], &[]);
    for key in [
        r#""schema_version": 1"#,
        "partial_fractions",
        "factorial(n: Whole)",
    ] {
        assert!(capabilities.stdout.contains(key), "{key}");
    }
    let (bad, _) = veri_io(&["check", "--json", "-"], &[], Some("answer missing"));
    assert_eq!(bad.exit, Exit::Failure);
    assert!(
        bad.stdout
            .contains(r#""kind": "unknown_name", "line": 1, "column": 8"#)
    );
    let (ok, _) = veri_io(&["check", "--json", "-"], &[], Some("answer 1"));
    expect(&ok, "{\"ok\": true, \"error\": null}\n", "", Exit::Success);
    let (run, _) = veri_io(
        &["run", "--json", "-"],
        &[],
        Some("answer solve (x-2)*(x^5-x-1)=0 for x"),
    );
    assert!(
        run.stdout
            .contains(r#""complete": false, "verified": true, "rejected": []"#)
    );
    let (estimate, _) = veri_io(
        &["run", "--json", "-"],
        &[],
        Some("answer estimate (x^2-2)^2=0 for x in -2..2"),
    );
    assert!(
        estimate
            .stdout
            .contains(r#""root_count": "2", "all_roots_found": false"#)
    );
}

#[test]
fn no_clock_takes_the_clock_away() {
    let error = "error at line 1, column 8\n  today needs a clock, and the host gives none\n  write the date or time from the question into the program\n";
    let setup = format!("now {MOMENT}\n");
    let files = [("p.veri", "answer today()\n"), ("s.setup", setup.as_str())];
    for args in [
        &["run", "--no-clock", "p.veri"][..],
        &["check", "--no-clock", "p.veri"][..],
        &["run", "--no-clock", "--setup", "s.setup", "p.veri"][..],
    ] {
        expect(&veri_with_clock(args, &files), error, "", Exit::Failure);
    }
    let (out, _) = veri_io(&["--no-clock"], &[], Some("answer today()\n"));
    expect(&out, error, "", Exit::Success);
    let mut io = fake(&[], Some("\"answer now()\"\n"));
    io.clock = Some(fixed_clock);
    let out = execute(&["batch", "--no-clock"], &mut io);
    assert!(
        out.stdout.contains(r#""kind": "no_clock""#),
        "{}",
        out.stdout
    );
    let out = veri_with_clock(&["run", "--no-clock", "--now", MOMENT, "p.veri"], &files);
    expect(
        &out,
        "",
        &format!("--no-clock cannot be used with --now or --offset\n{USAGE}\n"),
        Exit::UsedWrongly,
    );
}

#[test]
fn batch_applies_its_flags_to_every_request() {
    let stdin = "\"answer sum([i for i in 1..100])\"\n\"answer 2\"\n";
    let (out, _) = veri_io(&["batch", "--steps", "5"], &[], Some(stdin));
    let lines: Vec<&str> = out.stdout.lines().collect();
    assert_eq!(lines.len(), 2, "{}", out.stdout);
    assert!(
        lines[0].contains(r#""kind": "out_of_steps""#),
        "{}",
        lines[0]
    );
    assert!(lines[1].contains(r#""text": "2""#), "{}", lines[1]);
    let setup = "tool price(item: Text) gives Number\n  \"bolt\" -> 2.5\n";
    let stdin =
        "\"answer price(\\\"bolt\\\")\"\n\"answer today()\"\n\"answer price(\\\"nut\\\")\"\n";
    let (out, _) = veri_io(
        &["batch", "--setup", "s.setup", "--now", MOMENT],
        &[("s.setup", setup)],
        Some(stdin),
    );
    let lines: Vec<&str> = out.stdout.lines().collect();
    assert_eq!(lines.len(), 3, "{}", out.stdout);
    assert!(lines[0].contains(r#""text": "2.5""#), "{}", lines[0]);
    assert!(
        lines[1].contains(r#""text": "date(2026, 12, 13)""#),
        "{}",
        lines[1]
    );
    assert!(lines[2].contains("no result given for"), "{}", lines[2]);
    let (out, _) = veri_io(&["batch", "--json"], &[], Some(""));
    expect(
        &out,
        "",
        &format!("unknown flag for veri batch: --json\n{USAGE}\n"),
        Exit::UsedWrongly,
    );
    let (out, _) = veri_io(&["batch", "--setup", "missing.setup"], &[], Some(""));
    expect(
        &out,
        "",
        "cannot read missing.setup: no such file\n",
        Exit::UsedWrongly,
    );
    let (out, _) = veri_io(
        &["batch", "--setup", "bad.setup"],
        &[("bad.setup", "steps many\n")],
        Some(""),
    );
    assert_eq!(out.exit, Exit::UsedWrongly);
    assert!(
        out.stderr.starts_with("bad.setup: line 1"),
        "{}",
        out.stderr
    );
    assert!(USAGE.contains(
        "\n  veri batch [--setup <file>] [--now <moment> | --offset <hours> | --no-clock] [--steps N] [--memory N] [--tool-calls N] [--depth N] [--digits N]\n"
    ));
}

#[test]
fn the_stack_allowance_follows_the_memory_limit() {
    use verilang_cli::{STACK_ALLOWANCE, STACK_FLOOR, stack_allowance};
    let mib = |n: u64| Limits {
        memory_bytes: n << 20,
        ..Limits::DEFAULT
    };
    assert_eq!(stack_allowance(&Limits::DEFAULT), 64 << 20);
    assert_eq!(stack_allowance(&mib(1)), STACK_FLOOR);
    assert_eq!(stack_allowance(&mib(300)), 300 << 20);
    assert_eq!(stack_allowance(&mib(1 << 20)), STACK_ALLOWANCE);
    // A recursion that needs more stack than the memory limit stops with
    // too_deep_calls, and runs once --memory is raised.
    let mut sums = String::from("f(n - 1)");
    for j in 0..95 {
        sums = format!("sum([{sums} for j{j} in 1..1])");
    }
    let program = format!(
        "define f(n: Nat) gives Nat\n  when n is 0: 1\n  otherwise: {sums}\nanswer f(150)\n"
    );
    let files = [("p.veri", program.as_str())];
    let out = veri(&["run", "p.veri"], &files);
    assert_eq!(out.exit, Exit::Failure);
    assert!(
        out.stdout
            .ends_with("\n  calls nested deeper than the stack allows\n"),
        "{}",
        out.stdout
    );
    let out = veri(&["run", "--memory", "1024", "p.veri"], &files);
    expect(&out, "answer: 1\nevidence: computed\n", "", Exit::Success);
}

#[test]
fn no_clock_reproduces_the_corpus_cases_without_a_clock() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../corpus/errors/");
    for case in ["no-clock", "no-clock-now"] {
        let read = |ext: &str| {
            std::fs::read_to_string(format!("{dir}{case}.{ext}"))
                .expect("a corpus file")
                .replace("\r\n", "\n")
        };
        let files = [("p.veri", read("veri"))];
        let files: Vec<(&str, &str)> = files.iter().map(|(n, t)| (*n, t.as_str())).collect();
        let out = veri_with_clock(&["run", "--no-clock", "p.veri"], &files);
        assert_eq!(out.stdout, read("expected"), "{case}");
    }
}
