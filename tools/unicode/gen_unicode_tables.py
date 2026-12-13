"""Generate the committed Unicode tables of `verilang-core::unicode`.

Usage (Python 3.13, standard library only):

    python tools/unicode/gen_unicode_tables.py <tables.rs> <testdata/mod.rs>

`<tables.rs>` is `src/tables.rs` and `<testdata/mod.rs>` is `tests/testdata/mod.rs` of the
crate `unicode-segmentation-1.13.3` in the local cargo registry. Both hold Unicode 17.0 data;
only the data is read from them (code point ranges and the official grapheme break test
cases), never their code.

The script writes two files beside `crates/verilang-core/src/unicode/mod.rs`:

- `tables.rs`: one sorted table of code point ranges, each with the grapheme class that the
  rules in `grapheme.rs` use. A class combines the Grapheme_Cluster_Break property with the
  Indic_Conjunct_Break property (UAX #29, rule GB9c) and Extended_Pictographic (rule GB11).
  Code points in no range have the class `Other`.
- `grapheme_break_test.txt`: the official GraphemeBreakTest cases, one per line, in the
  format of GraphemeBreakTest.txt: `÷ 0061 × 0308 ÷`.

The script checks the assumptions the combined class rests on and stops with an error if the
input breaks one, rather than writing a wrong table.
"""

import hashlib
import pathlib
import re
import sys

UNICODE_VERSION = (17, 0, 0)
MAX_CP = 0x110000

# The combined classes, in the order of the Rust enum `Class` in grapheme.rs.
CLASSES = [
    "Other", "Cr", "Lf", "Control", "Prepend", "SpacingMark", "L", "V", "T", "Lv", "Lvt",
    "RegionalIndicator", "Pictographic", "Consonant", "Extend", "ExtendIncb", "Linker", "Zwj",
]

# Category names in the input, mapped to Grapheme_Cluster_Break values (and the two extra
# properties the input folds into the same table).
INPUT_CATEGORIES = {
    "GC_CR": "Cr", "GC_LF": "Lf", "GC_Control": "Control", "GC_Extend": "Extend",
    "GC_Extended_Pictographic": "Pictographic", "GC_InCB_Consonant": "Consonant",
    "GC_L": "L", "GC_LV": "Lv", "GC_LVT": "Lvt", "GC_Prepend": "Prepend",
    "GC_Regional_Indicator": "RegionalIndicator", "GC_SpacingMark": "SpacingMark",
    "GC_T": "T", "GC_V": "V", "GC_ZWJ": "Zwj",
}

CHAR = r"'\\u\{([0-9a-fA-F]+)\}'"


def fail(message):
    sys.exit(f"gen_unicode_tables: {message}")


def section(source, start_marker, end_marker):
    start = source.find(start_marker)
    if start < 0:
        fail(f"cannot find {start_marker!r}")
    end = source.find(end_marker, start)
    if end < 0:
        fail(f"cannot find the end {end_marker!r} after {start_marker!r}")
    return source[start:end]


def check_version(source):
    match = re.search(r"pub const UNICODE_VERSION: \(u64, u64, u64\) = \((\d+), (\d+), (\d+)\);", source)
    if match is None:
        fail("the tables file names no UNICODE_VERSION")
    found = tuple(int(part) for part in match.groups())
    if found != UNICODE_VERSION:
        fail(f"the tables file is Unicode {found}, not {UNICODE_VERSION}")


def read_tables(path):
    source = path.read_text(encoding="utf-8")
    check_version(source)

    # Grapheme_Cluster_Break, with Extended_Pictographic and InCB=Consonant folded in.
    gcb = ["Other"] * MAX_CP
    body = section(source, "const grapheme_cat_table:", "];")
    entries = re.findall(CHAR + r",\s*" + CHAR + r",\s*(GC_\w+)\)", body)
    if len(entries) < 1000:
        fail(f"only {len(entries)} grapheme ranges found")
    for lo, hi, name in entries:
        if name not in INPUT_CATEGORIES:
            fail(f"unknown grapheme category {name}")
        for cp in range(int(lo, 16), int(hi, 16) + 1):
            if gcb[cp] != "Other":
                fail(f"U+{cp:04X} has two grapheme categories")
            gcb[cp] = INPUT_CATEGORIES[name]

    # InCB=Extend.
    incb_extend = [False] * MAX_CP
    body = section(source, "const InCB_Extend_table:", "];")
    entries = re.findall(CHAR + r",\s*" + CHAR + r"\)", body)
    if len(entries) < 100:
        fail(f"only {len(entries)} InCB=Extend ranges found")
    for lo, hi in entries:
        for cp in range(int(lo, 16), int(hi, 16) + 1):
            incb_extend[cp] = True

    # InCB=Linker.
    incb_linker = [False] * MAX_CP
    body = section(source, "pub fn is_incb_linker", "\n}")
    entries = re.findall(CHAR, body)
    if len(entries) < 10:
        fail(f"only {len(entries)} InCB=Linker code points found")
    for cp in entries:
        incb_linker[int(cp, 16)] = True

    return source, gcb, incb_extend, incb_linker


def combine(gcb, incb_extend, incb_linker):
    classes = [""] * MAX_CP
    for cp in range(MAX_CP):
        g = gcb[cp]
        extend = incb_extend[cp]
        linker = incb_linker[cp]
        if extend and linker:
            fail(f"U+{cp:04X} is both InCB=Extend and InCB=Linker")
        if g == "Extend":
            classes[cp] = "Linker" if linker else ("ExtendIncb" if extend else "Extend")
        elif g == "Zwj":
            if not extend or linker:
                fail(f"U+{cp:04X} is ZWJ but not InCB=Extend")
            classes[cp] = "Zwj"
        else:
            if extend or linker:
                fail(f"U+{cp:04X} has InCB=Extend or Linker but grapheme category {g}")
            classes[cp] = g
    return classes


def ranges(classes):
    out = []
    start = 0
    for cp in range(1, MAX_CP + 1):
        if cp == MAX_CP or classes[cp] != classes[start]:
            if classes[start] != "Other":
                out.append((start, cp - 1, classes[start]))
            start = cp
    return out


def describe(path):
    data = path.read_bytes()
    parts = path.resolve().parts
    # Name the file from the crate folder down, so the header does not hold a home path.
    crate = [i for i, part in enumerate(parts) if part.startswith("unicode-segmentation")]
    name = "/".join(parts[crate[-1]:] if crate else parts[-1:])
    return f"{name} (sha256 {hashlib.sha256(data).hexdigest()})"


def write_tables(out_path, input_desc, table):
    lines = [
        "// GENERATED FILE: do not edit. Regenerate with",
        "//     python tools/unicode/gen_unicode_tables.py <tables.rs> <testdata/mod.rs>",
        f"// Input: {input_desc}",
        f"// Unicode version: {'.'.join(str(p) for p in UNICODE_VERSION)}",
        "//",
        "// Grapheme classes (Grapheme_Cluster_Break combined with Indic_Conjunct_Break and",
        "// Extended_Pictographic), as sorted, disjoint, inclusive code point ranges. A code point",
        "// in no range has the class `Other`.",
        "",
        "use super::grapheme::Class::{self, *};",
        "",
        "/// Sorted, disjoint, inclusive ranges `(first, last, class)`.",
        f"pub(super) static CLASS_RANGES: [(u32, u32, Class); {len(table)}] = [",
    ]
    per_line = 3
    for i in range(0, len(table), per_line):
        chunk = table[i:i + per_line]
        lines.append("    " + " ".join(f"(0x{lo:05X}, 0x{hi:05X}, {name})," for lo, hi, name in chunk))
    lines.append("];")
    lines.append("")
    out_path.write_text("\n".join(lines), encoding="utf-8", newline="\n")


STRING = r'"((?:[^"\\]|\\.)*)"'


def unescape(literal):
    out = []
    i = 0
    while i < len(literal):
        ch = literal[i]
        if ch == "\\":
            match = re.match(r"\\u\{([0-9a-fA-F]+)\}", literal[i:])
            if match is None:
                fail(f"unexpected escape in test string {literal!r}")
            out.append(chr(int(match.group(1), 16)))
            i += match.end()
        else:
            out.append(ch)
            i += 1
    return "".join(out)


def parse_cases(body, with_legacy):
    pattern = r"\(\s*" + STRING + r",\s*&\[(.*?)\]"
    if with_legacy:
        pattern += r",\s*&\[(.*?)\]"
    pattern += r"\s*\)"
    cases = []
    for match in re.finditer(pattern, body, re.DOTALL):
        text = unescape(match.group(1))
        # For TEST_DIFF the first list is the extended clusters, the second the legacy ones.
        clusters = [unescape(s) for s in re.findall(STRING, match.group(2))]
        if "".join(clusters) != text or any(c == "" for c in clusters):
            fail(f"test case {match.group(0)[:60]!r} does not split its text")
        cases.append(clusters)
    return cases


def read_tests(path):
    source = path.read_text(encoding="utf-8")
    if "Public/17.0.0/ucd/auxiliary/GraphemeBreakTest.txt" not in source:
        fail("the test data does not name GraphemeBreakTest.txt of Unicode 17.0.0")
    same_body = section(source, "pub const TEST_SAME:", "pub const TEST_DIFF:")
    diff_body = section(source, "pub const TEST_DIFF:", "pub const TEST_WORD:")
    same = parse_cases(same_body, False)
    diff = parse_cases(diff_body, True)
    expected = same_body.count('("') + diff_body.count('("')
    if len(same) + len(diff) != expected:
        fail(f"parsed {len(same) + len(diff)} test cases, expected {expected}")
    return same + diff


def write_tests(out_path, input_desc, cases):
    lines = [
        "# GENERATED FILE: do not edit. Regenerate with",
        "#     python tools/unicode/gen_unicode_tables.py <tables.rs> <testdata/mod.rs>",
        f"# Input: {input_desc}",
        f"# Unicode version: {'.'.join(str(p) for p in UNICODE_VERSION)}",
        "# The official extended grapheme cluster test cases (GraphemeBreakTest.txt), one per line:",
        "# ÷ marks a boundary, × a place with no boundary, code points in hexadecimal.",
        f"# cases: {len(cases)}",
    ]
    for clusters in cases:
        parts = ["÷"]
        for cluster in clusters:
            parts.append(" × ".join(f"{ord(c):04X}" for c in cluster))
            parts.append("÷")
        lines.append(" ".join(parts))
    lines.append("")
    out_path.write_text("\n".join(lines), encoding="utf-8", newline="\n")


def main():
    if len(sys.argv) != 3:
        fail("usage: gen_unicode_tables.py <unicode-segmentation tables.rs> <testdata/mod.rs>")
    tables_path = pathlib.Path(sys.argv[1])
    tests_path = pathlib.Path(sys.argv[2])
    out_dir = pathlib.Path(__file__).resolve().parents[2] / "crates" / "verilang-core" / "src" / "unicode"
    if not (out_dir / "mod.rs").is_file():
        fail(f"cannot find {out_dir / 'mod.rs'}")

    _, gcb, incb_extend, incb_linker = read_tables(tables_path)
    table = ranges(combine(gcb, incb_extend, incb_linker))
    write_tables(out_dir / "tables.rs", describe(tables_path), table)

    cases = read_tests(tests_path)
    write_tests(out_dir / "grapheme_break_test.txt", describe(tests_path), cases)
    print(f"wrote {len(table)} ranges and {len(cases)} test cases to {out_dir}")


if __name__ == "__main__":
    main()
