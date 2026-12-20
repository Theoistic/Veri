//! One test per checking error of output.md section 5 and per rule of
//! grammar.md section 3, each with the exact rendered text. Where the corpus
//! has the case (`corpus/errors/<kind>*.expected`), the text is the corpus's.

use super::tests::{err, err_scope, err_with, ok, ok_with, run, scope_without_math};

fn same(src: &str, expected: &str) {
    assert_eq!(err(src), expected, "program:\n{src}");
}

const PRICE: &[&str] = &["price(item: Text) gives Number"];

// -- unknown_name -------------------------------------------------------------

#[test]
fn unknown_name() {
    same(
        "let paid = 3 * 9\nanswer 30 - paied",
        "error at line 2, column 13\n  unknown name: paied\n  did you mean: paid",
    );
}

#[test]
fn unknown_name_no_hint() {
    same(
        "answer qqq + 1",
        "error at line 1, column 8\n  unknown name: qqq",
    );
}

#[test]
fn unknown_name_when_clause() {
    same(
        "define f(n: Nat) gives Nat\n  when zzz is 0: 1\n  otherwise: 2\n\nanswer f(1)",
        "error at line 2, column 8\n  unknown name: zzz",
    );
}

#[test]
fn unknown_name_pattern_is_not_a_named_value() {
    same(
        "type Pet is cat or dog\ndefine f(p: Pet) gives Nat\n  when p is cot: 1\n  otherwise: 2\nanswer f(cat)",
        "error at line 3, column 13\n  unknown name: cot\n  did you mean: cat",
    );
}

#[test]
fn a_name_is_declared_before_it_is_used() {
    same(
        "let a = b\nlet b = 1\nanswer a",
        "error at line 1, column 9\n  unknown name: b",
    );
}

#[test]
fn a_body_does_not_see_top_level_lets() {
    same(
        "let rate = 2\ndefine f(x: Number) gives Number = x * rate\nanswer f(1)",
        "error at line 2, column 40\n  unknown name: rate",
    );
}

#[test]
fn a_binder_ends_with_its_form() {
    same(
        "let total = count c in \"abc\" where c = \"a\"\nanswer c",
        "error at line 2, column 8\n  unknown name: c",
    );
}

// -- unknown_function ---------------------------------------------------------

#[test]
fn unknown_function() {
    same(
        "answer summ([1, 2])",
        "error at line 1, column 8\n  unknown function: summ\n  did you mean: sum",
    );
}

#[test]
fn unknown_function_suggests_a_definition() {
    same(
        "define double(x: Number) gives Number = 2 * x\nanswer doubel(2)",
        "error at line 2, column 8\n  unknown function: doubel\n  did you mean: double",
    );
}

#[test]
fn unknown_function_names_of_other_languages_come_first() {
    let hint = |src: &str| err(src).rsplit("\n  ").next().map(str::to_string);
    assert_eq!(
        hint("answer len([1])").as_deref(),
        Some("did you mean: length")
    );
    assert_eq!(hint("answer str(1)").as_deref(), Some("did you mean: text"));
    assert_eq!(
        hint("answer ceil(1)").as_deref(),
        Some("did you mean: ceiling")
    );
    assert_eq!(hint("answer print(1)").as_deref(), Some("use answer"));
    assert_eq!(
        hint("answer range(5)").as_deref(),
        Some("write 0..4; a range includes both ends")
    );
    assert_eq!(
        hint("let n = 3\nanswer range(2, n)").as_deref(),
        Some("write 2..n - 1; a range includes both ends")
    );
    // No name the table answers is a library function, or the row would
    // never be given.
    for row in crate::syntax::FUNCTION_ALIASES {
        for name in row.written {
            assert!(
                !crate::library::is_library_function(name),
                "{name} is a library function"
            );
        }
    }
}

#[test]
fn hints_for_a_text_or_a_solved_system_where_another_value_is_meant() {
    same(
        "answer sort(\"cab\")",
        "error at line 1, column 8\n  expected List of T, found Text\n  for the characters write: [c for c in \"cab\"]",
    );
    same(
        "symbol a\nlet fit = solve a + 1 = 3 for a\nanswer fit.a",
        "error at line 3, column 12\n  fit has no field a\n  write solution(fit, a)",
    );
}

// -- unknown_type -------------------------------------------------------------

#[test]
fn unknown_type() {
    same(
        "define f(x: Numbr) gives Number = x\n\nanswer f(1)",
        "error at line 1, column 13\n  unknown type: Numbr\n  did you mean: Number",
    );
}

#[test]
fn unknown_type_single_letter() {
    same(
        "define f(x: A) gives Number = 1\nanswer f(1)",
        "error at line 1, column 13\n  unknown type: A",
    );
}

#[test]
fn unknown_type_as_domain() {
    same(
        "type Pet is cat or dog\nanswer count p in Pett where p = cat",
        "error at line 2, column 19\n  unknown type: Pett\n  did you mean: Pet",
    );
}

#[test]
fn a_type_is_declared_before_it_is_used() {
    same(
        "define f(p: Pet) gives Nat = 1\ntype Pet is cat or dog\nanswer f(cat)",
        "error at line 1, column 13\n  unknown type: Pet\n  did you mean: Set",
    );
}

#[test]
fn a_type_form_without_meaning() {
    same(
        "define f(x: List) gives Number = 1\nanswer f([1])",
        "error at line 1, column 13\n  unknown type: List",
    );
}

// -- unknown_field ------------------------------------------------------------

#[test]
fn unknown_field() {
    same(
        "let s = (a: 1, b: 2)\nanswer s.c",
        "error at line 2, column 10\n  s has no field c\n  did you mean: a",
    );
    same(
        "let s = (total: 1, b: 2)\nanswer s.totl",
        "error at line 2, column 10\n  s has no field totl\n  did you mean: total",
    );
}

#[test]
fn unknown_field_of_a_value_that_is_no_record() {
    same(
        "let n = 5\nanswer n.a",
        "error at line 2, column 10\n  n has no field a",
    );
}

// -- name_taken ---------------------------------------------------------------

#[test]
fn name_taken() {
    same(
        "let a = 1\nlet a = 2\nanswer a",
        "error at line 2, column 5\n  a is already defined at line 1\n  choose another name",
    );
}

#[test]
fn name_taken_built_in() {
    same(
        "type Length is short or long\n\nanswer short",
        "error at line 1, column 6\n  Length is built in\n  choose another name",
    );
    same(
        "type Weekday is a or b\nanswer a",
        "error at line 1, column 6\n  Weekday is built in\n  choose another name",
    );
}

#[test]
fn name_taken_library_function() {
    same(
        "define sum(x: Number) gives Number = x\n\nanswer sum(1)",
        "error at line 1, column 8\n  sum is a library function\n  choose another name",
    );
    same_with(
        PRICE,
        "tool sum(x: Number) gives Number\nanswer 1",
        "error at line 1, column 6\n  sum is a library function\n  choose another name",
    );
}

fn same_with(tools: &[&str], src: &str, expected: &str) {
    assert_eq!(err_with(tools, src), expected, "program:\n{src}");
}

#[test]
fn name_taken_by_another_function() {
    same(
        "define f(x: Number) gives Number = x\ndefine f(y: Number) gives Number = y\nanswer f(1)",
        "error at line 2, column 8\n  f is already defined at line 1\n  choose another name",
    );
    same_with(
        PRICE,
        "tool price(item: Text) gives Number\ndefine price(x: Text) gives Number = 1\nanswer 1",
        "error at line 2, column 8\n  price is already defined at line 1\n  choose another name",
    );
    same_with(
        PRICE,
        "define price(x: Text) gives Number = 1\nanswer 1",
        "error at line 1, column 8\n  price is built in\n  choose another name",
    );
}

#[test]
fn name_taken_binder_reusing_a_let() {
    same(
        "let n = 3\nanswer count n in 1..5 where n > 2",
        "error at line 2, column 14\n  n is already defined at line 1\n  choose another name",
    );
}

#[test]
fn name_taken_parameter_twice() {
    same(
        "define f(x: Number, x: Number) gives Number = x\nanswer f(1, 2)",
        "error at line 1, column 21\n  x is already defined at line 1\n  choose another name",
    );
}

#[test]
fn name_taken_named_value_in_two_types() {
    same(
        "type Fruit is apple or orange\ntype Colour is red or orange\nanswer red",
        "error at line 2, column 23\n  orange is already defined at line 1\n  choose another name",
    );
}

#[test]
fn name_taken_weekday_value() {
    same(
        "let monday = 1\nanswer monday",
        "error at line 1, column 5\n  monday is built in\n  choose another name",
    );
    same(
        "type Day is monday or funday\nanswer funday",
        "error at line 1, column 13\n  monday is built in\n  choose another name",
    );
}

#[test]
fn name_taken_let_named_like_a_named_value() {
    same(
        "type Pet is cat or dog\nlet cat = 1\nanswer cat",
        "error at line 2, column 5\n  cat is already defined at line 1\n  choose another name",
    );
    same(
        "let cat = 1\ntype Pet is cat or dog\nanswer cat",
        "error at line 2, column 13\n  cat is already defined at line 1\n  choose another name",
    );
}

#[test]
fn name_taken_field_twice() {
    same(
        "answer (a: 1, a: 2)",
        "error at line 1, column 15\n  a is already defined at line 1\n  choose another name",
    );
    same(
        "define f(r: (a: Number, a: Number)) gives Number = 1\nanswer 1",
        "error at line 1, column 25\n  a is already defined at line 1\n  choose another name",
    );
}

#[test]
fn name_taken_unit_spelling() {
    same(
        "unit apple or apples\nunit apple\nanswer 1",
        "error at line 2, column 6\n  apple is already defined at line 1\n  choose another name",
    );
    same(
        "unit km\nanswer 1",
        "error at line 1, column 6\n  km is built in\n  choose another name",
    );
}

#[test]
fn a_let_may_share_a_name_with_a_parameter_and_a_function() {
    ok("define f(x: Number) gives Number = x\nlet x = 2\nlet time = 1.5 h\nanswer f(x) + 1");
    ok("let time = 1.5 h\nanswer time(14, 30)");
}

#[test]
fn two_forms_may_bind_the_same_name() {
    ok(
        "check (count c in \"aa\" where c = \"a\") = 2\ncheck (count c in \"ab\" where c = \"a\") = 1",
    );
}

// -- function_as_value --------------------------------------------------------

#[test]
fn function_as_value() {
    same(
        "answer sum",
        "error at line 1, column 8\n  sum is a function\n  call it with brackets: sum(xs)",
    );
    same(
        "define half(x: Number) gives Number = x / 2\nanswer half + 1",
        "error at line 2, column 8\n  half is a function\n  call it with brackets: half(x)",
    );
    same(
        "answer max",
        "error at line 1, column 8\n  max is a function\n  call it with brackets: max(a, b, …)",
    );
}

// -- unit_or_name -------------------------------------------------------------

#[test]
fn unit_or_name() {
    same(
        "let h = 2\nanswer 10 km/h",
        "error at line 2, column 14\n  h is both a unit and a name here\n  add brackets: (10 km) / h",
    );
    same(
        "let h = 2\nlet v = 10 km / 1 s\nanswer v in km/h",
        "error at line 3, column 16\n  h is both a unit and a name here\n  add brackets: (v in km) / h",
    );
}

#[test]
fn unit_or_name_after_a_star() {
    same(
        "let s = 2\nanswer 10 kg*s",
        "error at line 2, column 14\n  s is both a unit and a name here\n  add brackets: (10 kg) * s",
    );
}

#[test]
fn unit_or_name_directly_after_a_number() {
    same(
        "let h = 2\nanswer 10 h + 1 h",
        "error at line 2, column 11\n  h is both a unit and a name here\n  to multiply write: 10 * h",
    );
    same(
        "answer find m in 1..3 where 2m = 4 m",
        "error at line 1, column 30\n  m is both a unit and a name here\n  to multiply write: 2 * m",
    );
    same(
        "let s = 1\nanswer 3 s^2",
        "error at line 2, column 10\n  s is both a unit and a name here\n  to multiply write: 3 * s^2",
    );
    // Not in scope: a unit, as before.
    ok("answer 10 h + 1 h");
    ok("let a = find h in 1..2 where h > 1\nanswer 2 h");
    ok("let total = 2 h\nanswer total");
}

// -- wrong_type ---------------------------------------------------------------

#[test]
fn wrong_type() {
    same(
        "answer upper(5)",
        "error at line 1, column 8\n  expected Text, found Int",
    );
}

#[test]
fn wrong_type_operators() {
    same(
        "answer \"a\" + 1",
        "error at line 1, column 12\n  expected Text, found Int\n  write text(1)",
    );
    same(
        "answer \"Total: \" + (2 + 3)",
        "error at line 1, column 18\n  expected Text, found Number\n  write text(2 + 3)",
    );
    same(
        "answer \"a\" - \"b\"",
        "error at line 1, column 12\n  expected Number, found Text",
    );
    same(
        "answer [1] + 2",
        "error at line 1, column 12\n  expected List of Int, found Int",
    );
    same(
        "answer [1] + [\"a\"]",
        "error at line 1, column 12\n  expected List of Int, found List of Text",
    );
    same(
        "answer [1] - [1]",
        "error at line 1, column 12\n  expected Number, found List of Int",
    );
    same(
        "answer sqrt(9 m)",
        "error at line 1, column 8\n  expected Number, found Length",
    );
    same(
        "answer 1 + \"a\"",
        "error at line 1, column 10\n  expected Number, found Text",
    );
    same(
        "answer 1 and true",
        "error at line 1, column 10\n  expected Bool, found Int",
    );
    same(
        "answer not 1",
        "error at line 1, column 8\n  expected Bool, found Int",
    );
    same(
        "answer -\"a\"",
        "error at line 1, column 8\n  expected Number, found Text",
    );
    same(
        "check 1 = \"a\"",
        "error at line 1, column 9\n  expected Int, found Text",
    );
    same(
        "check [1, 2] contains \"a\"",
        "error at line 1, column 14\n  expected Int, found Text",
    );
    same(
        "check 5 contains 1",
        "error at line 1, column 9\n  expected List of Int, found Int",
    );
}

#[test]
fn wrong_type_conditions_and_branches() {
    same(
        "check 1 + 1",
        "error at line 1, column 7\n  expected Bool, found Number",
    );
    same(
        "answer if 1 then 2 else 3",
        "error at line 1, column 11\n  expected Bool, found Int",
    );
    same(
        "answer if true then 2 else \"a\"",
        "error at line 1, column 28\n  expected Int, found Text",
    );
    same(
        "answer count x in 1..3 where x + 1",
        "error at line 1, column 30\n  expected Bool, found Number",
    );
}

#[test]
fn wrong_type_items() {
    same(
        "answer [1, \"a\"]",
        "error at line 1, column 12\n  expected Int, found Text",
    );
    same(
        "answer {1: 2, \"a\": 3}",
        "error at line 1, column 15\n  expected Int, found Text",
    );
}

#[test]
fn wrong_type_arguments_of_definitions_and_tools() {
    same(
        "define f(n: Nat) gives Nat = n\nanswer f(\"a\")",
        "error at line 2, column 8\n  expected Nat, found Text",
    );
    same_with(
        PRICE,
        "answer price(5)",
        "error at line 1, column 8\n  expected Text, found Int",
    );
}

#[test]
fn wrong_type_result_of_a_definition() {
    same(
        "define f(n: Nat) gives Text = n\nanswer f(1)",
        "error at line 1, column 31\n  expected Text, found Nat",
    );
}

#[test]
fn wrong_type_pattern() {
    same(
        "define f(n: Nat) gives Nat\n  when n is \"a\": 1\n  otherwise: 2\nanswer f(1)",
        "error at line 2, column 13\n  expected Nat, found Text",
    );
}

#[test]
fn wrong_type_domain() {
    same(
        "answer count x in 5 where x > 1",
        "error at line 1, column 19\n  expected Range, found Int",
    );
}

#[test]
fn wrong_type_library_letter() {
    same(
        "answer first(5)",
        "error at line 1, column 8\n  expected List of T, found Int",
    );
}

#[test]
fn wrong_type_div_on_a_quantity_and_a_number() {
    same(
        "answer 7 m div 2",
        "error at line 1, column 12\n  expected Length, found Int",
    );
}

// -- wrong_argument_count -----------------------------------------------------

#[test]
fn wrong_argument_count() {
    same(
        "answer gcd(12)",
        "error at line 1, column 8\n  gcd takes 2 arguments, found 1",
    );
}

#[test]
fn wrong_argument_count_at_least() {
    same(
        "answer max()",
        "error at line 1, column 8\n  max takes at least 1 argument, found 0",
    );
}

#[test]
fn wrong_argument_count_define() {
    same(
        "define f(x: Number) gives Number = x\n\nanswer f(1, 2)",
        "error at line 3, column 8\n  f takes 1 argument, found 2",
    );
}

#[test]
fn wrong_argument_count_either() {
    same(
        "answer round(1, 2, 3)",
        "error at line 1, column 8\n  round takes 1 or 2 arguments, found 3",
    );
}

#[test]
fn wrong_argument_count_tool() {
    same_with(
        PRICE,
        "answer price()",
        "error at line 1, column 8\n  price takes 1 argument, found 0",
    );
}

// -- kind_mismatch ------------------------------------------------------------

#[test]
fn kind_mismatch() {
    same(
        "answer 3 km + 2 kg",
        "error at line 1, column 13\n  cannot combine Length and Mass",
    );
}

#[test]
fn kind_mismatch_currency() {
    same(
        "answer 5 USD + 3 EUR",
        "error at line 1, column 14\n  cannot combine Money in USD and Money in EUR",
    );
}

#[test]
fn kind_mismatch_temperature() {
    same(
        "answer 20 degC + 30 degC",
        "error at line 1, column 16\n  cannot combine Temperature and Temperature\n  use delta_degC for a change in temperature",
    );
}

/// units.md section 7: a temperature literal not in `K` times or divided
/// by a number is found by the checker, with the evaluator's text and place
/// (`corpus/errors/kind-mismatch-temperature-times-number`).
#[test]
fn kind_mismatch_temperature_literal_times_number() {
    let hint = "use delta_degC for a change in temperature";
    for (src, col, left, right) in [
        ("answer 2 * (20 degC)", 10, "Number", "Temperature"),
        ("answer 20 degC * 2", 16, "Temperature", "Number"),
        ("answer 20 degC / 2", 16, "Temperature", "Number"),
        ("answer (20 degF) / 2.5", 18, "Temperature", "Number"),
    ] {
        same(
            src,
            &format!(
                "error at line 1, column {col}\n  cannot combine {left} and {right}\n  {hint}"
            ),
        );
    }
    ok("answer 2 * 20 K");
    ok("answer 20 K / 2");
    // A name: only the evaluator knows the unit.
    ok("let t = 20 degC\nanswer 2 * t");
}

#[test]
fn kind_mismatch_quantity_and_number() {
    same(
        "answer 3 km + 1",
        "error at line 1, column 13\n  cannot combine Length and Number",
    );
    same(
        "check 3 km < 2 kg",
        "error at line 1, column 12\n  cannot combine Length and Mass",
    );
}

#[test]
fn kind_mismatch_date_step() {
    same(
        "answer date(2026, 1, 1) + 3 km",
        "error at line 1, column 25\n  cannot combine Date and Length",
    );
}

// -- cannot_convert -----------------------------------------------------------

#[test]
fn cannot_convert() {
    same(
        "answer 3 km in kg",
        "error at line 1, column 13\n  cannot convert Length to Mass",
    );
    same(
        "answer 3 months in days",
        "error at line 1, column 17\n  cannot convert Quantity in months to Duration\n  subtract two dates to count days",
    );
    same(
        "answer 5 in km",
        "error at line 1, column 10\n  cannot convert Number to Length",
    );
}

// -- not_a_number_here --------------------------------------------------------

#[test]
fn not_a_number_here() {
    same(
        "answer sin(1)",
        "error at line 1, column 8\n  sin(1) has no exact value\n  use: estimate sin(1)",
    );
    same(
        "let x = 1 + log(2 * 3)",
        "error at line 1, column 13\n  log(2 * 3) has no exact value\n  use: estimate log(2 * 3)",
    );
}

// -- infinite_domain ----------------------------------------------------------

#[test]
fn infinite_domain() {
    same(
        "answer count n in Nat where n < 5",
        "error at line 1, column 19\n  Nat has infinitely many values\n  use a range such as 1..100, or prove for every value",
    );
    for t in ["Int", "Number", "Text"] {
        let src = format!("check all x in {t}: true");
        let expected = format!(
            "error at line 1, column 16\n  {t} has infinitely many values\n  use a range such as 1..100, or prove for every value"
        );
        same(&src, &expected);
    }
    same(
        "answer [x for x in Nat]",
        "error at line 1, column 20\n  Nat has infinitely many values\n  use a range such as 1..100, or prove for every value",
    );
    same(
        "answer repeat s from 0 for x in Int: s + x",
        "error at line 1, column 33\n  Int has infinitely many values\n  use a range such as 1..100, or prove for every value",
    );
}

#[test]
fn prove_takes_every_number_and_any_type() {
    ok("prove all n in Nat: (n * n + n) mod 2 = 0");
    ok("prove all a, b in Number: (a + b)^2 = a^2 + 2 * a * b + b^2");
    ok("prove all n in Int: n mod 2 = 1 implies n * n mod 2 = 1");
    ok("prove all t in Text: length(t) >= 0");
    ok("type Pet is cat or dog\nprove all p in Pet: p = cat or p = dog");
}

// -- tool_mismatch ------------------------------------------------------------

#[test]
fn tool_mismatch() {
    same_with(
        PRICE,
        "tool weight(item: Text) gives Number\nanswer 1",
        "error at line 1, column 1\n  tool weight is not provided by the host",
    );
}

#[test]
fn tool_mismatch_declared() {
    same_with(
        PRICE,
        "tool price(item: Text) gives Text\nanswer price(\"bolt\")",
        "error at line 1, column 1\n  tool price is declared by the host as: price(item: Text) gives Number",
    );
}

#[test]
fn a_matching_tool_statement_checks() {
    let p = ok_with(
        &[
            "price(item: Text) gives Number",
            "lookup(query: Text) gives List of Text",
        ],
        "tool price(thing: Text) gives Number  -- current unit price\ntool lookup(query: Text) gives List of Text\nanswer price(\"bolt\")",
    );
    assert_eq!(p.tools.len(), 2);
}

// -- estimate_not_a_value -----------------------------------------------------

#[test]
fn estimate_not_a_value() {
    same(
        "let r = estimate sqrt(2)\nanswer r",
        "error at line 1, column 9\n  an estimate cannot be used in a calculation\n  write: answer estimate sqrt(2)",
    );
    same(
        "answer 1 + estimate sqrt(2) to 3 digits",
        "error at line 1, column 12\n  an estimate cannot be used in a calculation\n  write: answer estimate sqrt(2) to 3 digits",
    );
}

// -- answer_count, no_output --------------------------------------------------

#[test]
fn answer_count() {
    same(
        "answer 1\nanswer 2",
        "error at line 2, column 1\n  a program has at most one answer",
    );
}

#[test]
fn no_output() {
    same(
        "let x = 1",
        "error\n  nothing to report\n  add an answer, check or prove",
    );
    same(
        "",
        "error\n  nothing to report\n  add an answer, check or prove",
    );
}

#[test]
fn a_placed_error_comes_before_no_output() {
    same("let x = y", "error at line 1, column 9\n  unknown name: y");
}

// -- not_comparable -----------------------------------------------------------

#[test]
fn not_comparable() {
    same(
        "check set([1]) < set([2])",
        "error at line 1, column 16\n  values of type Set of Int cannot be compared",
    );
    same(
        "answer find x in 1..3 where x > 1 lowest [set([x])]",
        "error at line 1, column 42\n  values of type List of Set of Int cannot be compared",
    );
    same(
        "answer sort([{1: 2}, {3: 4}])",
        "error at line 1, column 8\n  values of type Map of Int to Int cannot be compared",
    );
    same(
        "answer max([(a: 1, b: set([2]))])",
        "error at line 1, column 8\n  values of type (a: Int, b: Set of Int) cannot be compared",
    );
    same(
        "answer search s from 0 until s = 3 lowest set([s]): [s + 1]",
        "error at line 1, column 43\n  values of type Set of Number cannot be compared",
    );
}

/// Lists, records and truth values have an order (library.md section 4).
#[test]
fn ordered_lists_records_and_truth_values() {
    for src in [
        "check false < true",
        "check [1, 2] < [1, 3]",
        "check 1..3 <= [1, 2, 3]",
        "check (age: 3, name: \"a\") > (age: 2, name: \"z\")",
        "answer sort([[2], [1, 5], []])",
        "answer max([(score: 3, name: \"b\"), (score: 5, name: \"a\")])",
        "answer min([true, false])",
        "answer find x in 1..3 where x > 1 lowest [x]",
    ] {
        ok(src);
    }
}

// -- math_not_installed -------------------------------------------------------

#[test]
fn math_not_installed() {
    assert_eq!(
        super::tests::err_scope(
            &super::tests::scope_without_math(),
            "answer estimate sqrt(2)"
        ),
        "error at line 1, column 8\n  estimate needs the mathematics library"
    );
}

// -- Errors reported before the program runs ----------------------------------

#[test]
fn not_a_whole_number_literal() {
    same(
        "answer gcd(2.5, 5)",
        "error at line 1, column 8\n  gcd needs a whole number, found 2.5",
    );
    same(
        "define f(n: Nat) gives Nat = n\n\nanswer f(1.5)",
        "error at line 3, column 8\n  f needs a whole number, found 1.5",
    );
    same(
        "define f(n: Nat) gives Nat = n\nanswer f(-1.5)",
        "error at line 2, column 8\n  f needs a whole number, found -1.5",
    );
    same(
        "answer 1.5..3",
        "error at line 1, column 11\n  a range needs a whole number, found 1.5",
    );
}

#[test]
fn invalid_argument_negative_nat_literal() {
    same(
        "define f(n: Nat) gives Nat = n\n\nanswer f(-1)",
        "error at line 3, column 8\n  f needs a whole number of at least 0, found -1",
    );
    same(
        "define f(n: Number) gives Nat = -1\nanswer f(1)",
        "error at line 1, column 33\n  f needs a whole number of at least 0, found -1",
    );
}

#[test]
fn invalid_argument_digits() {
    same(
        "answer estimate sqrt(2) to 0 digits",
        "error at line 1, column 28\n  digits needs a whole number from 1 to 1000, found 0",
    );
    same(
        "answer estimate sqrt(2) to 1001 digits",
        "error at line 1, column 28\n  digits needs a whole number from 1 to 1000, found 1001",
    );
    ok("answer estimate sqrt(2) to 1000 digits");
}

#[test]
fn invalid_argument_unit_factor_and_exponent() {
    same(
        "unit apple or apples\nunit none = 0 apples\nanswer 1",
        "error at line 2, column 13\n  a unit factor needs a positive number, found 0",
    );
    same(
        "answer 3 m^0",
        "error at line 1, column 12\n  a unit exponent needs a number other than 0, found 0",
    );
}

#[test]
fn invalid_argument_map_key_twice() {
    same(
        "answer {\"a\": 1, \"a\": 2}",
        "error at line 1, column 17\n  a map needs different keys, found \"a\" twice",
    );
    same(
        "answer {1: 1, 1.0: 2}",
        "error at line 1, column 15\n  a map needs different keys, found 1 twice",
    );
    ok("let k = \"a\"\nanswer {k: 1, \"a\": 2}");
}

#[test]
fn number_too_large_literal() {
    let src = format!("answer {}", "9".repeat(100_001));
    same(
        &src,
        "error at line 1, column 8\n  result would have more than 100000 digits",
    );
}

// -- The earliest error -------------------------------------------------------

#[test]
fn the_error_with_the_earliest_position_is_reported() {
    // The operator comes before the unknown name on its right.
    same(
        "answer \"a\" + 1 + zzz",
        "error at line 1, column 12\n  expected Text, found Int\n  write text(1)",
    );
    // An error in a later definition body comes after an earlier statement's.
    same(
        "answer f(1) + qqq\ndefine f(x: Number) gives Number = zzz",
        "error at line 1, column 15\n  unknown name: qqq",
    );
    // The answer count at line 2 comes before an error at line 3.
    same(
        "answer 1\nanswer 2\nlet x = zzz",
        "error at line 2, column 1\n  a program has at most one answer",
    );
}

#[test]
fn a_body_may_call_a_later_definition() {
    ok(
        "define even(n: Nat) gives Bool\n  when n is 0: true\n  otherwise: odd(n - 1)\ndefine odd(n: Nat) gives Bool\n  when n is 0: false\n  otherwise: even(n - 1)\nanswer even(10)",
    );
}

// -- Algebra ---------------------------------------------------------

#[test]
fn forms_of_algebra_check() {
    for src in [
        "symbol a, b\nanswer a + b",
        "answer solve 3 * x + 7 = 22 for x",
        "let d = differentiate 2 for x\nanswer d with x = 1",
        "symbol x\nlet f = 1\nanswer f with x = 1",
        "answer expand(1)",
        "define f(x: Formula) gives Number = 1\nanswer 1",
        "answer solution(solve x = 1 for x)",
        "symbol x\nanswer sqrt(x) + abs(x) + sin(x) + cos(x) + exp(x) + log(x)",
        "symbol x\nanswer round(x with x = 2.5)",
        "symbol x\ncheck (x with x = 1) < 2",
        "answer solve [x + y = 3, x - y = 1] for [x, y]",
        "symbol x\nlet s = solve x^2 = 4 for x\nanswer s",
    ] {
        let _ = ok(src);
    }
}

/// Every checking error of the forms of algebra, with its exact text.
#[test]
fn errors_of_algebra() {
    let cases: &[(&str, &str)] = &[
        (
            "let x = 1\nsymbol x\nanswer 1",
            "error at line 2, column 8\n  x is already defined at line 1\n  choose another name",
        ),
        (
            "symbol x\nsymbol x\nanswer 1",
            "error at line 2, column 8\n  x is already defined at line 1\n  choose another name",
        ),
        (
            "symbol x\nlet x = 1\nanswer 1",
            "error at line 2, column 5\n  x is already defined at line 1\n  choose another name",
        ),
        (
            "let x = 2\nanswer solve x = 1 for x",
            "error at line 2, column 24\n  x is already defined at line 1\n  choose another name",
        ),
        (
            "answer solve x = 1 for x\nlet x = 1",
            "error at line 2, column 5\n  x is already defined at line 1\n  choose another name",
        ),
        (
            "let d = differentiate x^2 for x\ndefine f(x: Number) gives Number = x\nanswer d",
            "error at line 2, column 10\n  x is already defined at line 1\n  choose another name",
        ),
        (
            "symbol x\nanswer [x for x in 1..3]",
            "error at line 2, column 15\n  x is already defined at line 1\n  choose another name",
        ),
        (
            "symbol x\nanswer x with y = 1",
            "error at line 2, column 15\n  unknown name: y\n  did you mean: x",
        ),
        (
            "symbol x\nlet y = 2\nanswer x with y = 1",
            "error at line 3, column 15\n  expected Formula, found Int",
        ),
        (
            "symbol x\nanswer x with x = \"a\"",
            "error at line 2, column 19\n  expected Formula, found Text",
        ),
        (
            "answer solve \"a\" = 1 for x",
            "error at line 1, column 14\n  expected Formula, found Text",
        ),
        (
            "answer differentiate \"a\" for x",
            "error at line 1, column 22\n  expected Formula, found Text",
        ),
        (
            "symbol x\nanswer x mod 2",
            "error at line 2, column 10\n  expected Number, found Formula",
        ),
        (
            "symbol x\nanswer x + \"a\"",
            "error at line 2, column 10\n  expected Formula, found Text",
        ),
        (
            "symbol x\nanswer sort([x, x])",
            "error at line 2, column 8\n  values of type Formula cannot be compared",
        ),
        (
            "answer sin(1)",
            "error at line 1, column 8\n  sin(1) has no exact value\n  use: estimate sin(1)",
        ),
        (
            "answer solution(1)",
            "error at line 1, column 8\n  expected Solutions, found Int",
        ),
        (
            "answer sqrt(-4)",
            "error at line 1, column 8\n  sqrt(-4) has no exact value\n  a negative number has no real square root",
        ),
        (
            "symbol x\nanswer [n for n in Formula]",
            "error at line 2, column 20\n  Formula has infinitely many values\n  use a range such as 1..100, or prove for every value",
        ),
    ];
    for (src, want) in cases {
        assert_eq!(err(src), *want, "{src}");
    }
}

#[test]
fn solve_and_differentiate_need_the_mathematics_library() {
    assert_eq!(
        err_scope(&scope_without_math(), "answer solve x = 1 for x"),
        "error at line 1, column 8\n  solve needs the mathematics library"
    );
    assert_eq!(
        err_scope(&scope_without_math(), "answer differentiate x^2 for x"),
        "error at line 1, column 8\n  differentiate needs the mathematics library"
    );
    // expand and simplify are core functions.
    assert!(run(&scope_without_math(), "symbol x\nanswer expand(x)").is_ok());
}

// -- the state of repeat and search -----------------------------------------

#[test]
fn an_empty_start_takes_its_item_type_from_the_step() {
    let s = "let xs = repeat s from [] for i in 1..1: [\"a\"]\n";
    same(
        &format!("{s}answer [x + 1 for x in xs]"),
        "error at line 2, column 11\n  expected Text, found Int\n  write text(1)",
    );
    same(
        &format!("{s}answer sum(xs)"),
        "error at line 2, column 8\n  expected List of Number, found List of Text",
    );
    same(
        &format!("{s}answer flatten([xs, [1]])"),
        "error at line 2, column 21\n  expected List of Text, found List of Int",
    );
    same(
        "define f(n: Nat) gives List of Nat = repeat s from [] for i in 1..1: [\"a\"]\nanswer f(1)",
        "error at line 1, column 38\n  expected List of Nat, found List of Text",
    );
    same(
        "let p = search s from [] until length(s) > 0: [[\"a\"]]\nanswer [x + 1 for x in get(p, 2)]",
        "error at line 2, column 11\n  expected Text, found Int\n  write text(1)",
    );
}

#[test]
fn a_state_that_nests_deeper_each_round_is_refused() {
    same(
        "answer repeat s from [] for i in 1..3: [s]",
        "error at line 1, column 40\n  expected List of List of Any, found List of List of List of Any",
    );
    same(
        "answer repeat s from [] for i in 1..40: [s, s]",
        "error at line 1, column 41\n  expected List of List of Any, found List of List of List of Any",
    );
}

#[test]
fn ordinary_states_still_check() {
    for src in [
        "answer repeat acc from [] for i in 1..5: flatten([acc, [i]])",
        "answer repeat s from 5 for r in 1..10: 2 * s - 3",
        "answer repeat s from (a: 0, b: []) for i in 1..3: (a: s.a + i, b: flatten([s.b, [i]]))",
        "answer repeat s from (a: [], b: [], c: []) for i in 1..3: (a: [1], b: s.a, c: s.b)",
        "answer repeat m from {} for i in 1..3: {\"k\": i}",
        "answer repeat s from [] for i in 1..3: [[]]",
        "answer repeat s from [] for i in 1..3: s",
        "answer search s from (x: 0, y: 0) until s.x = 2: [(x: s.x + 1, y: s.y)]",
        "answer search s from [] until length(s) = 2: [flatten([s, [1]])]",
    ] {
        ok(src);
    }
}

// -- when patterns ------------------------------------------------------------

#[test]
fn a_when_pattern_the_parameter_can_never_be() {
    same(
        "define f(n: Nat) gives Nat\n  when n is -1: 1\n  otherwise: 3\nanswer f(0)",
        "error at line 2, column 13\n  n needs a whole number of at least 0, found -1",
    );
    same(
        "define f(n: Int) gives Nat\n  when n is 0.5: 1\n  otherwise: 3\nanswer f(0)",
        "error at line 2, column 13\n  n needs a whole number, found 0.5",
    );
    ok("define f(n: Int) gives Nat\n  when n is -1: 1\n  otherwise: 3\nanswer f(0)");
}

#[test]
fn the_same_when_pattern_twice() {
    same(
        "define f(n: Nat) gives Nat\n  when n is 0: 1\n  when n is 0: 2\n  otherwise: 3\nanswer f(0)",
        "error at line 3, column 13\n  n needs different when patterns, found 0 twice",
    );
    ok(
        "define f(a: Nat, b: Nat) gives Nat\n  when a is 0: 1\n  when b is 0: 2\n  otherwise: 3\nanswer f(0, 0)",
    );
}
