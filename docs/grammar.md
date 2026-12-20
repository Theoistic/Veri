# Veri grammar

*A lightweight language for logic, reasoning and exact computation, designed to be written by language models.*

This is the formal grammar of Veri, all of it: every program described in [language-design.md](language-design.md) derives from it. The lexer, parser, printer and exported grammar are built from it. `veri grammar` prints it as GBNF; `veri grammar --ebnf` prints W3C EBNF and `veri grammar --textmate` a TextMate grammar. `veri grammar --model` prints a GBNF profile for generation that accepts programs in the canonical layout of section 7 only ([implementation-guide.md](implementation-guide.md) section 5.4).

Status: Draft for implementation.

If this document and the design document disagree on what a program means, the design document wins and this one is corrected. If they disagree on how a program is written, this one wins.

## 1. Notation

```
::=      is defined as
|        or
x?       x is optional
x*       zero or more x
x+       one or more x
( )      grouping
"let"    the literal text between the quotes
NAME     a token defined in section 2
```

A program is a sequence of tokens. Spaces, tabs and line breaks separate tokens and have no other meaning, so nothing in the grammar refers to them. A line break is a line feed; a carriage return directly before a line feed is ignored.

## 2. Lexical grammar

### 2.1 Characters

Outside text and comments, a program contains only printable ASCII characters, spaces, tabs and line breaks. Any other character there is the error `unexpected_character`, except `€`, `£` and `°`, which are slips (section 2.8). Inside comments, any Unicode character is allowed. Inside text, any Unicode character is allowed except a control character (section 2.6).

- A byte-order mark at the very start of a program is skipped.
- A tab counts as one column in the place of an error ([output.md](output.md) section 5, "Errors").
- A printable ASCII character that is no token, such as `@`, `#`, `~`, a backtick, or a backslash outside text, is `unexpected_character` with no hint. The hint about plain ASCII is given for non-ASCII characters only.

### 2.2 Comments

```
COMMENT ::= "--" (any character except a line break)*
```

A comment is not a token of the grammar: the productions never mention it. The parser attaches each comment to the syntax tree, and the printer puts it back (section 7.1). Two minus signs must be separated: `a - -b`, never `a--b`. A `--` directly after an operand character (a letter, digit, `_`, `)`, `]`, `"` or `%`) and directly before a character that can start an operand (a letter, digit, `(`, `[`, `"`, `-` or `.`) is a slip (section 2.8), as in `5--3`; any other `--` starts a comment, so `x -- note`, `x --note` and `x-- note` are comments. The formatter always prints the space.

### 2.3 Names

```
NAME      ::= [a-z] [A-Za-z0-9_]*          and not a reserved word
TYPE_NAME ::= [A-Z] [A-Za-z0-9]*
UNIT_NAME ::= NAME | TYPE_NAME             only in a unit position (section 4.3) or a unit statement
```

- A `NAME` that a program declares (with `let`, `define`, `symbol`, `type`, `tool`, a parameter, a binder, or as the unknown after `for`) must be lower case with underscores: `[a-z][a-z0-9_]*`. Any other declared name is the reading error `bad_name` (`names are lower case with underscores: myVar`, hint `did you mean: my_var`). The wider pattern exists so that unit spellings such as `degC` can be written; a spelling declared with `unit` is a unit, not a name, and is not bound by this rule.
- A `TYPE_NAME` names a type: `Number`, `Pet`, `List`.
- Unit spellings are not reserved and not ordinary names. `m`, `s`, `h`, `min` and `USD` mean a unit only in a unit position, and are free for any other use elsewhere.
- The exported grammar lists the built-in unit spellings as the alternatives of `UNIT_NAME`. It omits units that a host or a program declares.

### 2.4 Reserved words

A reserved word is never a `NAME`. A program cannot use one as the name of a value, function, tool, parameter, binder, named value or symbol. Where a name is expected and a reserved word is found, the error is `reserved_name` (`… is a reserved word`, hint `choose another name`), reported while reading.

| Class | Words |
| --- | --- |
| Statement keywords | `let` `define` `type` `symbol` `unit` `tool` `check` `answer` `prove` |
| Expression keywords | `if` `find` `all` `some` `count` `repeat` `search` `solve` `differentiate` `estimate` |
| Structure words | `in` `where` `for` `from` `until` `with` `then` `else` `when` `is` `otherwise` `gives` `of` `to` `lowest` `highest` |
| Operators | `and` `or` `not` `implies` `div` `mod` `contains` |
| Values | `true` `false` |
| Algebra | `factor` `partial_fractions` `pi` |

Use `factor(f)` for polynomial factors and `partial_fractions(f)` for rational functions. `pi` is exact. `e` is not reserved and is an ordinary name: Euler's number is written `exp(1)` ([library.md](library.md) section 6, "Formulas").

One word is not reserved and is recognised only in its own position: `digits`, which is also a library function, is a word only directly after `to N` in `estimate`.

### 2.5 Numbers

```
DIGITS       ::= [0-9] ( "_"? [0-9] )*
NUMBER       ::= DIGITS ( "." DIGITS )? ( "e" "-"? DIGITS )? "%"?
PLAIN_NUMBER ::= a NUMBER whose text is [0-9]+
```

| Written | Value |
| --- | --- |
| `42`, `1_000_000` | A whole number. Underscores are ignored |
| `19.99`, `0.1` | An exact decimal: `0.1` is `1/10` |
| `6.02e23`, `1.5e-3` | Exact: the decimal times a power of ten. `1.5e-3` is `3/2000` |
| `15%`, `2.5%` | Exact: the number divided by 100 |

- `DIGITS` is part of the spelling of a `NUMBER` and is never a token by itself.
- A digit is required on both sides of the point: `.5` and `5.` are errors.
- `1..10` is the number `1`, the range operator, and the number `10`. A point followed by a second point is never part of a number.
- The exponent letter is a lower-case `e` followed directly by a digit or a minus sign. `2e3` is always a number. `2 e` is the number `2` followed by the name `e`, which is read as a unit and gives `unknown_unit` with the hint `to multiply write: 2 * e`.
- `%` is part of a number only when it directly follows its digits and is not directly followed by a digit, a letter or `(`. Any other `%` is a slip (section 2.8).
- A comma is never part of a number, and a comma that looks like a thousands separator is an error, not two numbers: one to three digits not starting with `0`, directly followed by one or more groups of `,` and exactly three digits, the last group not followed by a digit. `[1,500]`, `[1,000,000]` and `[100,200,300]` are `bad_number`; `[1,2,3]`, `[10,20]`, `[0,100]` and `[1, 500]` are lists.
- A number has no sign. `-7` is the minus operator applied to `7`.
- `PLAIN_NUMBER` is not a separate token. It is a `NUMBER` written with plain digits: no point, exponent, underscore or `%`. It is required in two places, a unit exponent (section 4.3) and the `N` of `to N digits` (section 4.4). Any other `NUMBER` there is the error `expected`, with the message `expected a whole number, found …`.

### 2.6 Text

```
TEXT   ::= '"' ( ESCAPE | any character except '"', '\' and a control character )* '"'
ESCAPE ::= '\"' | '\\' | '\n' | '\t'
```

Text is always in double quotes. A backslash followed by anything other than the four escapes is an error. A control character is one of U+0000 to U+001F and U+007F to U+009F; this includes the line feed and the tab, so a text literal never contains a raw line break or tab and writes `\n` and `\t` instead. A raw line break inside a text literal is the error `unclosed_text` at the opening quote, with the hint `add a closing "`. Any other raw control character inside a text literal is the error `unexpected_character`, with the hint `write a line break as \n and a tab as \t`. A tool result cannot contain a control character other than a line feed or a tab, so every text value can be written with these four escapes.

### 2.7 Symbols

```
+  -  *  /  ^        arithmetic
=  !=  <  <=  >  >=  comparison; = also names (section 5)
..                   range
.                    field access
,  :  (  )  [  ]  {  }
%                    only as the last character of a NUMBER (section 2.5)
```

The lexer takes the longest symbol that matches: `<=` is one token, and `..` is one token.

### 2.8 Slips

These are not part of the language. The lexer, or for `is in` and `elif` the parser, recognises them only to give a one-line hint, and the program is rejected with the error `slip`. A `…` in a hint is filled from the program: `x%` gives `for a percentage write: x / 100`.

| Written | Hint |
| --- | --- |
| `==` | `use = to compare` |
| `&&`, `\|\|` | `use and, or` |
| `!` not followed by `=` | `use not` |
| `**` | `use ^` |
| `--` directly between two operands, as in `5--3` (section 2.2) | `write 5 - -3, or put a space before -- to start a comment` |
| `%` between two operands, as in `15%3` or `a % b`, and anywhere not listed below except as the last character of a number (section 2.5) | `use mod` |
| `'text'` | `use double quotes` |
| `;` anywhere outside text and comments | `statements need no terminator` |
| `x is in xs`: `is` followed by `in` in an expression | `write: xs contains x` |
| `$`, `€`, `£` | `use the currency code after the number: 5 USD` |
| `°`, as in `°C` or `°F` | `use degC, degF` |
| `x%`, after a name or a closing bracket, with no operand after it | `for a percentage write: … / 100` |
| `15 %`, after a number and a space | `write …%` |
| `in %` | `to show a percentage multiply by 100` |
| `//` | `use div; a comment starts with --` |
| `#` | `a comment starts with --` |
| `...` | `write a range with two points: …` |
| `elif`, where the parser stops at it | `write: else if` |

## 3. Statements

```
program        ::= statement*

statement      ::= let_stmt | define_stmt | type_stmt | symbol_stmt | unit_stmt
                 | tool_stmt | check_stmt | answer_stmt | prove_stmt

let_stmt       ::= "let" NAME "=" expr
check_stmt     ::= "check" expr
answer_stmt    ::= "answer" expr
prove_stmt     ::= "prove" all_expr

symbol_stmt    ::= "symbol" NAME ( "," NAME )*
type_stmt      ::= "type" TYPE_NAME "is" NAME ( "or" NAME )*
unit_stmt      ::= "unit" unit_body
unit_body      ::= UNIT_NAME ( "or" UNIT_NAME )* ( "=" NUMBER unit_expr )?
tool_stmt      ::= "tool" tool_signature
tool_signature ::= NAME "(" params? ")" "gives" type

define_stmt    ::= "define" NAME "(" params? ")" "gives" type define_body
define_body    ::= "=" expr
                 | when_clause+ otherwise_clause?
when_clause      ::= "when" NAME "is" pattern ":" expr
otherwise_clause ::= "otherwise" ":" expr
pattern        ::= "-"? NUMBER | TEXT | "true" | "false" | NAME

params         ::= param ( "," param )*
param          ::= NAME ":" type
```

`tool_signature` is also what a host passes to `Session::declare_tool`, without the word `tool`: `price(item: Text) gives Number`. `unit_body` is likewise what a host passes to `Session::declare_unit`: `apple or apples`, `dozen = 12 apples`.

The `all` form of a `prove` statement is its claim: `prove all n in Nat: (n * n + n) mod 2 = 0`. Anything else after `prove` is the reading error `expected` (`expected all, found …`), with the hint that [output.md](output.md) section 5, "Errors", gives. A domain in a claim is any finite domain (a range, list, set, text, or a type with finitely many values) or one of `Nat`, `Int` and `Number`. `Nat`, `Int` and `Number` are allowed as domains only there; in every other form they are the error `infinite_domain` (section 4.4). A claim over any other type, such as `Text`, is not an error: no method applies to it, so its verdict is `unknown`.

Rules that the grammar alone does not express:

- A program has at most one `answer` statement, and at least one statement that produces output: `answer`, `check` or `prove`.
- A name is declared before it is used, with two exceptions: a `define` body may call any function of the program, including itself and functions defined later; and the unknown after `for` is a symbol from the start of its statement.
- A value name cannot be reused while it is in scope: a binder cannot hide an outer `let`, parameter or binder. Two separate scopes may use the same name, so two functions can each have a parameter `x`, and two `count` forms one after the other can each bind `c`.
- A `define` body sees its parameters, named values and every function of the program, so definitions may call each other. It does not see top-level `let` names, so a top-level `let` may have the same name as a parameter.
- Values and functions are named separately. A `NAME` directly followed by `(` is a function; any other `NAME` is a value. A value may therefore share its name with a function: `let time = 1.5 h` beside `time(14, 30)`. A function name without brackets is an error.
- A `define` or `tool` cannot take the name of a library function ([library.md](library.md)) or of another function.
- A `tool` statement states a tool the program expects. It must match a tool the host declared, in name, parameter types and result type. Otherwise the error is `tool_mismatch`: `tool … is not provided by the host`, or `tool … is declared by the host as: …`.
- A `define` body may call a tool.
- The unknown after `for` in `solve`, `differentiate` and `estimate` is a symbol from the start of its statement to the end of the program, so `slope with x = 4` in a later statement is valid. It is an error if the name is already a value, and no later `let`, binder or parameter may take the name. Naming the same symbol in several of these forms is one symbol used several times, not a reuse.
- A named value belongs to one type. Two `type` statements cannot list the same name.
- Built-in type and kind names cannot be declared again: the error is `name_taken`, with `… is built in`.
- `Nat`, `Int` and `Number` are three types. A whole-number literal has the type `Int`, so `[1, 2]` is a `List of Int`. How the three are accepted for one another, and how a value is checked when it is passed or returned, is given in [implementation-guide.md](implementation-guide.md) section 6.2, "Types".
- A `TYPE_NAME` in a type position or as a domain that is neither built in nor declared with `type` is the error `unknown_type` (`unknown type: Numbr`, hint `did you mean: Number`). A single capital letter such as `A` is no exception.
- Every statement starts with a statement keyword, and a statement keyword appears nowhere else. A statement therefore ends where the next statement keyword begins, or at the end of the program. No terminator exists.
- In a `when` clause the `NAME` before `is` is one of the function's parameters; any other name there is `unknown_name`. A `NAME` used as a pattern is a named value, declared with `type` or belonging to a built-in type, such as `monday`.
- In `unit dozen = 12 apples`, the units on the right are already declared. The factor is positive; a zero factor is `invalid_argument`, reported before the program runs.
- A `unit` statement may name a built-in currency code again. It changes nothing, and lets one program run on runtimes with different built-in lists ([units.md](units.md) section 7, "Temperature and currency").

## 4. Expressions

### 4.1 Operators

From loosest to tightest. Each level is defined in terms of the next.

```
expr        ::= implies_expr
implies_expr::= or_expr ( "implies" implies_expr )?
or_expr     ::= and_expr ( "or" and_expr )*
and_expr    ::= not_expr ( "and" not_expr )*
not_expr    ::= "not" not_expr | comparison
comparison  ::= word_expr ( "!=" word_expr | "contains" word_expr | ( chain_op word_expr )+ )?
chain_op    ::= "=" | "<" | "<=" | ">" | ">="
word_expr   ::= range_expr ( "in" unit_expr | "with" NAME "=" additive )*
range_expr  ::= additive ( ".." additive )?
additive    ::= term ( ( "+" | "-" ) term )*
term        ::= unary ( ( "*" | "/" | "div" | "mod" ) unary )*
unary       ::= "-" unary | power
power       ::= postfix ( "^" exponent )?
exponent    ::= "-" exponent | power
postfix     ::= primary ( "." NAME )*
```

| Level | Operators | Groups | Example |
| --- | --- | --- | --- |
| 1 (loosest) | `implies` | To the right | `a implies b implies c` is `a implies (b implies c)` |
| 2 | `or` | To the left | |
| 3 | `and` | To the left | |
| 4 | `not` | Prefix | `not a = b` is `not (a = b)` |
| 5 | `=` `!=` `<` `<=` `>` `>=` `contains` | Chains, except `!=` and `contains` | `1 < x < 10` is `1 < x and x < 10` |
| 6 | `in`, `with` | To the left | `a + b in km` is `(a + b) in km` |
| 7 | `..` | Does not repeat | `1..n + 1` is `1..(n + 1)` |
| 8 | `+` `-` | To the left | |
| 9 | `*` `/` `div` `mod` | To the left | |
| 10 | `-` (minus sign) | Prefix | `-2^2` is `-(2^2)`, which is `-4` |
| 11 | `^` | To the right | `2^3^2` is `2^(3^2)`; `2^-3` is allowed |
| 12 (tightest) | `.field`, calls, brackets | | `s.a` |

- In a chain, each middle operand is evaluated once. A chain stops like `and`: once a link is false, later operands are not evaluated. `!=` and `contains` take exactly two operands and cannot appear in a chain: `a != b != c` or `xs contains x contains y`, or either beside another comparison, is the error `chain_not_allowed` (`… cannot be chained`).
- `xs contains x` tests membership: of a value in a list, set or range, of a key in a map, or of a piece of text in another text. `not xs contains x` is its negation.
- The word `in` has two uses in an expression: after a binder name (section 4.4), and before a unit. In a type, after `Quantity` or `Money`, it is also before a unit (section 4.5). `x in xs`, where what follows `in` is not a unit, is the error `not_a_unit` (section 4.3).
- The word `is` appears only in `type … is` and `when … is`. `x is in xs` is a slip (section 2.8).
- After `in` or `with`, nothing tighter can continue the expression. `d in km * 2` is an error; the program writes `(d in km) * 2`.
- `with` replaces one symbol. Several are written one after another: `f with x = 1 with y = 2`. A comma-separated list would be ambiguous inside a call's arguments.
- An expression nests at most 200 levels deep, counting every level of the expression tree: brackets, operators and keyword forms. A deeper one is the reading error `too_deep` (`nested deeper than 200 levels`).
- A chain of one level that groups to the left (`+` and `-`; `*`, `/`, `div` and `mod`; `and`; `or`) is a tree that nests one level per operator, `a + b + c` being `(a + b) + c`. A flat chain counts as one level plus its deepest operand. The parser reads a program in two steps. First it builds every chain as its tree, except a chain whose tree, at the depth where it stands, would pass 200 levels, which it reads flat. If the program is still too deep, it reads it again with every chain of three or more terms flat, a bracketed chain of the same level joining the chain it starts (`(a + b) + c` is one chain of three terms). If that reading fits, the program is read so; otherwise the error is the one of the first reading, at its place. So a program reads exactly when it fits with each such chain counted as one level, and `1 + 1 + … + 1` may have any number of terms, wherever it stands. It means exactly what the tree means: the same order of evaluation, the same stop of `and` and `or`, the same result and the same errors. `^`, the prefix operators, `in`, `with`, `.field` and `else if` keep the limit.

### 4.2 Primary expressions

```
primary     ::= NUMBER unit_expr?
              | TEXT | "true" | "false" | "pi"
              | NAME
              | call
              | "(" expr ")"
              | record | list | list_build | map
              | keyword_form

call        ::= ( NAME | "factor" | "partial_fractions" ) "(" ( expr ( "," expr )* )? ")"
record      ::= "(" NAME ":" expr ( "," NAME ":" expr )* ")"
list        ::= "[" ( expr ( "," expr )* )? "]"
list_build  ::= "[" expr "for" binders ( "where" expr )? "]"
map         ::= "{" ( expr ":" expr ( "," expr ":" expr )* )? "}"
```

- A call is a name directly followed by an opening bracket. Only a name can be called.
- `(` followed by `NAME` and `:` opens a record. Any other `(` opens a bracketed expression. The parser looks two tokens ahead here. The only other place it looks more than one token ahead is unit continuation (section 4.3), which looks up to three tokens ahead.
- `[` opens a list. If `for` follows the first element, it is a list being built.
- A record, and a record type (section 4.5), names each field once. The same field name twice is `name_taken`.
- `.NAME` names a field that the record has. Any other name there is `unknown_field` (`… has no field …`, hint `did you mean: …`).
- Two expressions never stand side by side. The one exception is a number followed by a unit.

### 4.3 Quantities and units

```
unit_expr   ::= unit_term ( ( "*" | "/" ) unit_term )*
unit_term   ::= UNIT_NAME ( "^" "-"? PLAIN_NUMBER )?
```

A unit position is one of exactly three places: directly after a `NUMBER`, directly after the `in` operator, and directly after `in` in a type (`Quantity in km/h`, `Money in USD`, section 4.5).

- `NUMBER unit_expr` is a quantity: `3 km`, `90 km/h`, `9.81 m/s^2`, `5 USD`.
- A `NAME` or `TYPE_NAME` directly after a `NUMBER` is always read as a unit. If it is not a known unit spelling, the error is `unknown_unit`, a reading error. Its hint is the first that applies: the hint of [units.md](units.md) section 8, "Names that are rejected with a hint"; `did you mean: …` for a known spelling that differs only in case, or, when the spelling written has at least three characters, is within edit distance 1 of it, or 2 when it has at least six; otherwise `to multiply write: 3 * x`. So `3 Km` gives `did you mean: km`, and `3 x` gives `to multiply write: 3 * x`. The `N` of `to N digits` is not an expression, so `digits` after it is not a unit.
- A number ending in `%` cannot take a unit.
- After the first unit, a `*` or `/` continues the unit only if the next token is a known unit spelling that is not directly followed by `(`. A name followed by `(` is always a call. In `2 m * 3 m` the `*` is ordinary multiplication, because `3` is not a unit; in `5 USD * min(a, b)` it multiplies by the result of `min`. Deciding this takes up to three tokens of look-ahead: the operator, the spelling, and whether `(` follows.
- After `in`, in an expression or in a type, a known unit spelling must follow. Anything else is the error `not_a_unit` (`in must be followed by a unit, found …`). It has four hints, and gives the first that applies: after `solve … for x`, `solve takes no range; use find for whole numbers or estimate for a numerical root`; before `offset(`, `to change the offset write: at_offset(…, offset(…))`; before a name, a number, a text or a bracket, `to test membership write: … contains …`; after a bare number, `for inches write: … inch`. The `…` are filled in from the program. Only two spellings after `in` count as a misspelt unit and are `unknown_unit` instead, with the hint above: one listed in units.md section 8, "Names that are rejected with a hint", and one that differs from a known unit only in case, as in `d in Km`. Edit distance is not used after `in`, so `x in xs` and `x in set` are `not_a_unit` with the membership hint. `in` converts units and nothing else: a moment is shown in another offset with the library function `at_offset`.
- A unit exponent is a `PLAIN_NUMBER` with an optional minus sign, and is not zero. A zero exponent is `invalid_argument`, reported before the program runs.
- Whether a spelling is a known unit comes from the unit table: the built-in units, those the host declared, and those declared earlier in the program with `unit`. This is the one place where parsing depends on declarations. Everything else in the grammar is fixed: nothing a program declares changes how it is parsed.
- A name directly after a number is always read as a unit. When that spelling is also a value name in scope, the checker reports `unit_or_name` instead of choosing: after `let h = 5`, `2 h` gives the hint `to multiply write: 2 * h`. The same error applies to a spelling after `*` or `/` that would continue a unit and is also a name in scope. Its hint asks for brackets: in `10 km/h` with a variable `h`, the hint is `add brackets: (10 km) / h`, and in `10 kg*s` with a variable `s`, `add brackets: (10 kg) * s`. The program writes that or renames the variable.
- A unit cannot follow a name or a bracket. A computed value gets a unit by multiplying: `x * 1 km`.

### 4.4 Keyword forms

Each begins with an expression keyword. A form that ends in an `expr` extends as far to the right as it can; a form that ends in a closing word or bracket ends there. To end one early, put it in brackets.

```
keyword_form ::= if_expr | find_expr | all_expr | some_expr | count_expr
               | repeat_expr | search_expr
               | solve_expr | differentiate_expr | estimate_expr

if_expr      ::= "if" expr "then" expr "else" expr

find_expr    ::= "find"  binders ( "where" expr )? ( ( "lowest" | "highest" ) expr )?
count_expr   ::= "count" binders ( "where" expr )?
all_expr     ::= "all"   binders ":" expr
some_expr    ::= "some"  binders ":" expr

binders      ::= binder_group ( "," binder_group )*
binder_group ::= NAME ( "," NAME )* "in" domain
domain       ::= range_expr | TYPE_NAME

repeat_expr  ::= "repeat" NAME "from" expr
                 ( "for" NAME "in" domain | "until" expr ) ":" expr
search_expr  ::= "search" NAME "from" expr "until" expr ( "lowest" expr )? ":" expr

solve_expr         ::= "solve" relation "for" NAME
                     | "solve" "[" relation ( "," relation )* "]"
                       "for" "[" NAME ( "," NAME )* "]"
relation           ::= word_expr ( "=" | "<" | "<=" | ">" | ">=" ) word_expr
differentiate_expr ::= "differentiate" word_expr "for" NAME
estimate_expr      ::= "estimate" word_expr
                       ( "=" word_expr "for" NAME "in" range_expr )?
                       ( "to" PLAIN_NUMBER "digits" )?
```

- `else` is required, so an `if` never has two readings.
- `find x, y in Pet` gives both names the same domain. `find x in 1..9, y in Pet` gives each its own.
- The `where` of `find` and `count` is optional: with none, every case of the domains counts, as with `where true`. `find x in 1..9 lowest (x - 4)^2` and `count x in xs` need no condition.
- `lowest` and `highest` follow the condition of a `find`, or its binders when it has none, and `lowest` follows the goal of a `search`. `count` takes neither. The expression after `lowest` or `highest` is an `expr`: in a `find` it ends at the end of the form, and in a `search` at the `:`. What they select is given in [language-design.md](language-design.md), "Search, solve and estimate".
- The word `in` that ends a binder group is part of the binder. It is never the unit operator there, because a binder name is not an expression.
- A domain is a `range_expr` or a `TYPE_NAME`, told apart by the capital letter.
- The domain of `find`, `count`, `all`, `some`, list building and `repeat … for` must be finite: a range, list, set, text, or a type with finitely many values. `Nat`, `Int`, `Number` and `Text` there are the error `infinite_domain` (`… has infinitely many values`, hint `use a range such as 1..100, or prove for every value`). The one exception is the claim of a `prove` statement, whose domains section 3 gives.
- In `solve`, `differentiate` and `estimate`, the name after `for` is the unknown and needs no `symbol` declaration (section 3 gives its scope). In `estimate` with an equation, the range after `in` is required.
- `solve` has no range or domain clause. A problem with whole-number unknowns in a range is written with `find`.
- `estimate expr = expr` without `for` is an error.
- The `N` of `to N digits` is a `PLAIN_NUMBER` from 1 to 1000. A number outside that range is `invalid_argument`, reported before the program runs.
- An `estimate` form is allowed only directly after `answer`, as the whole expression of an `answer` statement. Anywhere else it is the error `estimate_not_a_value` (`an estimate cannot be used in a calculation`, hint `write: answer estimate …`).
- A `[` directly after `solve` opens a system of equations, and the unknowns are then also given as a list: `solve [x + y = 3, x - y = 1] for [x, y]`.

### 4.5 Types

Types appear after the `:` of a parameter and after `gives`. A binder domain may be a `TYPE_NAME` only (section 4.4).

```
type        ::= "Map" "of" type "to" type
              | TYPE_NAME ( "of" type )?
              | "Quantity" "in" unit_expr
              | "Money" "in" UNIT_NAME
              | record_type
record_type ::= "(" NAME ":" type ( "," NAME ":" type )* ")"
```

In the second alternative the `TYPE_NAME` is not `Map`, `Quantity` or `Money`; each of those takes only its own form. `to` belongs to `Map` only, so `Map of List of Text to Number` has one reading: a map from lists of text to numbers.

| Written | Means |
| --- | --- |
| `Number`, `Nat`, `Int`, `Text`, `Bool`, `Formula`, `Date`, `Time`, `Moment`, `Offset`, `Weekday`, `Solutions` | The built-in types |
| `Pet` | A type declared with `type` |
| `List of Number`, `Set of Text` | A list or set of that type |
| `Map of Text to Number` | A map from keys to values |
| `Length`, `Mass`, `Duration`, `Area`, `Volume`, `Speed`, `Energy`, `Power`, `Pressure`, `Temperature`, `TemperatureChange`, `Data`, `DataRate` | A quantity of that kind |
| `Quantity in km/h`, `Quantity in apples`, `Quantity in months`, `Quantity in EUR/USD` | A quantity of the same kind as that unit, in any unit of the kind |
| `Money in USD` | A quantity of money in one currency |
| `(a: Number, b: Number)` | A record |

`Whole` in [library.md](library.md) signatures is not a type: it marks a `Number` argument that is checked to be whole. A program cannot write it.

## 5. How ambiguity is avoided

The grammar is meant to be parsed by a hand-written recursive-descent parser with a Pratt loop for section 4.1. These are the points where a reader, or a parser, might see two readings, and the rule that leaves one.

| Situation | Rule |
| --- | --- |
| Where a statement ends | At the next statement keyword. Statement keywords are reserved and appear nowhere else |
| `f (x)` against `f` then `(x)` | Two expressions never stand side by side, so a name followed by `(` is always a call |
| `=` as naming against comparing | Directly after `let NAME`, after `unit` spellings, after `with NAME`, and as a `define` body it names. Everywhere else it compares |
| `in` as binder against unit conversion | The `in` that ends a binder group is the binder. After an expression it converts, and a unit must follow, or the error is `not_a_unit`. In a type, after `Quantity` or `Money`, it names the unit (section 4.5). `in` never tests membership |
| `contains` | Always membership, at the level of the comparisons, with exactly two operands |
| `is` | Only in `type … is` and `when … is`. `is` followed by `in` in an expression is the slip `x is in xs` |
| `to` | After `Map of type` in a type, and before `N digits` in `estimate`. No other type takes `to` |
| `or` in `type` and `unit` against logic | In a `type` or `unit` statement it separates alternatives; no expression is being parsed there |
| `:` in records, maps, typed parameters, after binders and in clauses | Each is read in its own position: after a name inside `(`, after a key inside `{`, after a parameter name, after a binder list, a `repeat` or `search` header, a `when` pattern or `otherwise` |
| `(` as record against brackets | Two tokens of look-ahead: `(`, `NAME`, `:` is a record |
| A keyword form inside a larger expression | It extends as far to the right as its production allows. `2 * count x in xs where x > 0 + 1` counts where `x > 0 + 1`, while `differentiate f for x * 2` is `(differentiate f for x) * 2`; brackets end a form early |
| `,` after a binder domain | It starts another binder group. A domain is a `range_expr` or a `TYPE_NAME`, neither of which contains a comma outside brackets. In a `find` or `count` with no `where`, it does so only when names and `in` follow, so `[count x in xs, 2]` is a list of two items |
| A name directly after a number | Always a unit. An unknown spelling is `unknown_unit`, and one that is also a variable is `unit_or_name`; never a name beside a number |
| `*` or `/` after a unit | It continues the unit only if the next token is a known unit spelling not directly followed by `(`. Up to three tokens of look-ahead |
| A unit continued after `*` or `/` by a spelling that is also a variable | The error `unit_or_name`, which asks for brackets; never a silent choice |
| `1..10` against decimals | A point is part of a number only when a digit follows it |
| `15%3` against `15%` | `%` belongs to a number only when no digit, letter or `(` follows it directly; otherwise it is a slip |
| `a--b` | The slip `--` (section 2.2): write `a - -b`. `a -- note` and `a-- note` are comments |

## 6. The design document's examples

Every example in the design document derives from this grammar. The table gives each program its corpus case name, the milestone or feature that delivers it, and the productions it exercises, so a change to a production shows which examples to re-check. Where one heading holds several programs, each has its own row.

| Example | Case | Delivered by | Productions beyond `let`, `answer` and arithmetic |
| --- | --- | --- | --- |
| Counting letters | `counting-letters` | 1 | `count_expr`, `binders` over `TEXT`, `comparison` |
| Following the money | `following-the-money` | 1 | `check_stmt`, trailing `COMMENT`, a blank line |
| Solving for x: `3 * x + 7 = 22` | `solving-for-x-linear` | Algebra | `solve_expr`, `relation` |
| Solving for x: `x^2 - 5 * x + 6 = 0` | `solving-for-x-quadratic` | Algebra | `solve_expr`, `power` |
| Solving for x: `sqrt(x + 3) = x - 3` | `solving-for-x-square-root` | Algebra | `solve_expr`, `call` (`sqrt`) |
| Solving for x: with `symbol a, b, c` | `solving-for-x-symbols` | Algebra | `symbol_stmt`, `solve_expr` |
| A quintic with one real root in the given interval | `estimate-quintic` | Algebra | `estimate_expr` with equation and range, `unary` in a range |
| When no exact answer exists: `sin(x) = 1 / 2` | `estimate-sine` | 2 | `estimate_expr` with equation and range, `call` (`sin`) |
| `answer estimate sqrt(2)` | `estimate-square-root` | 2 | `estimate_expr` without equation, `call` (`sqrt`) |
| Rate of change | `rate-of-change` | Algebra | `differentiate_expr`, `with`, a `with` operand of a `comparison` in brackets (section 7.3), trailing `COMMENT` |
| A logic puzzle | `logic-puzzle` | 2 | `type_stmt`, `find_expr`, one `binder_group` with three names, `TYPE_NAME` domain, `!=`, `and`, `call` (`distinct`) |
| A puzzle in digits | `send-more-money` | 2 | `find_expr`, one `binder_group` with eight names over a range, `call` (`distinct`), `!=`, `and`, a condition line longer than 100 characters with no break point (section 7.4) |
| Stepping through rounds | `stepping-through-rounds` | 1 | `repeat_expr` with `for` |
| A sequence of moves | `sequence-of-moves` | 2 | `search_expr`, `record`, `postfix` field access, `list` of records with a comment on each item, `call` (`min`) |
| The cheapest sequence | `cheapest-sequence` | 2 | `search_expr` with `lowest`, `record`, `postfix` field access, `list` of records broken by step 1 of section 7.4 |
| `answer find x, y in 1..19 where x + y = 20 highest x * y` | `highest-product` | 2 | `find_expr` with `highest`, one `binder_group` with two names over a range |
| A chain of tool calls | `chain-of-tool-calls` | 3 | `list_build`, `call` |
| Every case, or every number: `check all n in 1..1000: …` | `every-case` | 1 | `all_expr` over a range, `mod` |
| Every case, or every number: `prove all n in Nat: (n * n + n) mod 2 = 0` | `every-number` | 4 | `prove_stmt`, `all_expr` over a `TYPE_NAME` domain, `mod` |
| `prove all n in Nat: sum([i for i in 1..n]) = n * (n + 1) / 2` | `prove-induction` | 4 | `prove_stmt`, `all_expr`, `call` (`sum`) of a `list_build` over a range |
| `prove all a, b in Number: (a + b)^2 = a^2 + 2 * a * b + b^2` | `prove-polynomial-identity` | 4 | `prove_stmt`, one `binder_group` with two names, `power` |
| `prove all n in Nat: 2^n > n^2` | `prove-refuted` | 4 | `prove_stmt`, `power` on both sides of `>` |
| `prove all n in Nat: is_prime(n * n + n + 41)` | `prove-unknown` | 4 | `prove_stmt`, `call` (`is_prime`) |
| `prove all n in Int: n mod 2 = 1 implies n * n mod 2 = 1` | `prove-odd-square` | 4 | `prove_stmt`, `all_expr` over a `TYPE_NAME` domain, `implies`, `mod` |
| `prove all a, b in Int: a mod 2 = 1 and b mod 2 = 1 implies (a + b) mod 2 = 0` | `prove-odd-sum` | 4 | `prove_stmt`, one `binder_group` with two names, `and` inside `implies`, a bracketed `additive`, `mod` |
| `prove all n in Nat: n^2 >= n` | `prove-square-at-least` | 4 | `prove_stmt`, `power`, `>=` |
| Errors and limits: `let paid = 3 * 9`, then `answer 30 - paied` | `unknown-name` | 1 | `let_stmt`, `answer_stmt` |
| Tools: `tool price…`, `tool lookup…`, then `answer price("bolt")` | `tool-declarations` | 3 | `tool_stmt`, `tool_signature`, `type` with `of`, trailing `COMMENT`, `call` (`price`) with a `TEXT` argument |
| Quantities | `quantities` | 1 | `NUMBER unit_expr`, `/` on quantities, a value named like a function (`time`) |
| Units of the program's own | `own-units` | 1 | `unit_stmt` with spellings and with a definition, `in` |
| Dates and times | `dates-and-times` | 1 | `call`: `date`, `weekday`; `NUMBER unit_expr`: `45 days` |
| Counting the ways to climb stairs: `define ways(n: Nat) gives Nat` with `when` clauses, then `answer ways(50)` | `counting-stairs` | 1 | `define_stmt`, `when_clause`, `otherwise_clause`, `pattern`, recursive `call`, a blank line |

Each example becomes a corpus case under its name, in the `corpus/` folder for its area ([implementation-guide.md](implementation-guide.md) section 9.1, "The corpus"). The case `estimate-quintic` includes the exact count. The release suite holds the examples whose features ship in that release. The round-trip test parses and prints each case once its milestone is delivered.

## 7. Canonical layout

`veri format` prints every program one way. The rules are part of the grammar's contract because examples and tests are stored in this form. Every program shown as an example in any document is printed in this layout. Fragments that show how a text is read, or that show an error or slip, are exempt.

### 7.1 Comments and blank lines

- The syntax tree carries comments and blank lines. A statement has leading comments, each on its own line above it; an optional trailing comment, at the end of its last line; and a flag for a blank line before it.
- Inside a bracketed list broken over several lines (section 7.4, step 1), each item has the same: leading comments on their own lines above it, an optional trailing comment at the end of its last line, and a flag for a blank line before it.
- A comment anywhere else inside a statement becomes a leading comment of that statement.
- Leading comments are printed at the indentation of their statement or item. A trailing comment is printed two spaces after the code.
- A blank line is printed where the flag is set: one or more blank lines in the source become one. No blank line is printed before the first statement.
- Trees are compared with their comments and without their spans.

### 7.2 Spacing

- One statement per line, starting in the first column. `when` and `otherwise` clauses each go on their own line, indented two spaces.
- One space on each side of `=` and of every binary operator, except `^`, `..` and `.`: `3 * x + 7`, `2^10`, `1..10`, `s.a`.
- `/` has one space on each side in an expression and in a formula: `(c - b) / a`, `1 / 2`. It has none inside a unit expression: `km/h`. A fraction printed as a value in the output has none either: `7/3`.
- A unit expression has no spaces inside it: `9.81 m/s^2`, `kg*m/s^2`.
- A number and its unit have one space between them: `2 h`, `5 km/s`, `45 days`. A program may leave the space out, as in `2h` or `5km/s`; it means the same, and `veri format` puts the space back.
- Consecutive unary minus signs are separated by a space to avoid starting a comment. Other examples include `-x`, `a - -b`.
- `not` is followed by one space: `not xs contains x`.
- A colon has no space before it and one after, in every position: `(a: 0)`, `x: Number`, `all n in 1..10: n > 0`, `when x is 0: a`, `otherwise: a`.
- One space after a comma. None inside brackets.
- Nothing is aligned into columns. There is one space on each side of `=` and two spaces before a trailing comment, whatever the lines around them hold.
- Numbers are printed as written, including underscores, `e` and `%`.

### 7.3 Brackets

- Brackets whose removal leaves the parsed tree unchanged are removed.
- Brackets are always printed around a keyword form used as an operand.
- Brackets are always printed around an item of a list, record, map or call that ends with a `find` or `count` with no `where`, `lowest` or `highest`, which would otherwise take a binder group after the comma: `[(count x in xs), y in km]`.
- When the brackets of this layout would nest a program deeper than 200 levels (section 4.1), `veri format` leaves the program as written.
- Brackets are always printed around a `with` or `in` expression that is an operand of another operator: `check (slope with x = 4) > 0` stays as written, and `(d in km) * 2` keeps its brackets. A `with` or `in` that follows another groups to the left without brackets: `f with x = 1 with y = 2`.

### 7.4 Breaking long statements

A statement longer than 100 characters is broken by these steps, stopping as soon as every line fits.

1. If the statement ends with a bracketed list, record, map or call, its opening bracket stays on the first line, each item goes on its own line indented two spaces, followed by its comma except the last, and the closing bracket goes on its own line at the statement's indentation.
2. Otherwise the outermost keyword form is broken before each of `where`, `until`, `lowest`, `highest`, `for`, `then` and `else`, each on a new line indented two spaces.
3. Whenever step 2 has moved a condition to its own line and that condition is a chain of `and` or of `or`, each operand after the first goes on its own line, starting with the operator, indented two further spaces. This is done even if the line would fit, so that a puzzle reads one condition per line.
4. The steps are applied again to any line still too long.

A statement that contains a comment between its items is always broken by step 1. A line may still be longer than 100 characters when no step applies to it, for example a long text.

The logic puzzle of the design document is 120 characters on one line. It does not end with a bracket, so step 2 breaks it before `where`, and step 3 then puts each condition on its own line:

```
type Pet is cat or dog or fish

answer find ana, ben, cy in Pet
  where distinct(ana, ben, cy)
    and ana != cat
    and ben != dog
    and ben != cat
    and cy != fish
```

The water-jug program has a comment between its items, so step 1 breaks it whatever its length:

```
answer search s from (a: 0, b: 0) until s.b = 4: [
  (a: 3, b: s.b),  -- fill the small jug
  (a: s.a, b: 5),  -- fill the large jug
  (a: 0, b: s.b),  -- empty the small jug
  (a: s.a, b: 0),  -- empty the large jug
  (a: s.a - min(s.a, 5 - s.b), b: s.b + min(s.a, 5 - s.b)),  -- pour small into large
  (a: s.a + min(s.b, 3 - s.a), b: s.b - min(s.b, 3 - s.a))  -- pour large into small
]
```
