use super::grapheme::{Class, class_of, class_of_slow};
use super::tables::CLASS_RANGES;
use super::*;
use crate::testkit::{Rng, property};

/// The official cases, generated from GraphemeBreakTest.txt of Unicode 17.0.
const CONFORMANCE: &str = include_str!("grapheme_break_test.txt");

/// Each case of `CONFORMANCE` as its text and its clusters. Panics on a malformed line.
fn conformance_cases() -> Vec<(String, Vec<String>)> {
    let mut cases = Vec::new();
    for line in CONFORMANCE.lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split(' ').collect();
        assert_eq!(fields.first(), Some(&"÷"), "{line}");
        assert_eq!(fields.last(), Some(&"÷"), "{line}");
        let mut clusters = Vec::new();
        let mut current = String::new();
        for field in &fields[1..] {
            match *field {
                "÷" => clusters.push(std::mem::take(&mut current)),
                "×" => {}
                hex => {
                    let cp = u32::from_str_radix(hex, 16).unwrap();
                    current.push(char::from_u32(cp).unwrap());
                }
            }
        }
        cases.push((clusters.concat(), clusters));
    }
    cases
}

fn forward(text: &str) -> Vec<&str> {
    graphemes(text).collect()
}

fn backward(text: &str) -> Vec<&str> {
    let mut out: Vec<&str> = graphemes(text).rev().collect();
    out.reverse();
    out
}

/// Takes clusters from both ends in an order chosen by `rng`, then puts them back in order.
fn mixed(text: &str, rng: &mut Rng) -> Vec<String> {
    let mut iter = graphemes(text);
    let mut front = Vec::new();
    let mut back = Vec::new();
    loop {
        let next = if rng.chance(1, 2) {
            iter.next().map(|g| (true, g))
        } else {
            iter.next_back().map(|g| (false, g))
        };
        match next {
            Some((true, g)) => front.push(g.to_string()),
            Some((false, g)) => back.push(g.to_string()),
            None => break,
        }
    }
    // A fused iterator stays empty.
    assert!(iter.next().is_none() && iter.next_back().is_none());
    back.reverse();
    front.extend(back);
    front
}

#[test]
fn every_official_case_forward_and_backward() {
    let cases = conformance_cases();
    let stated: usize = CONFORMANCE
        .lines()
        .find_map(|l| l.strip_prefix("# cases: "))
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(cases.len(), stated);
    assert_eq!(cases.len(), 766);
    let mut rng = Rng::new(29);
    for (text, clusters) in &cases {
        assert_eq!(&forward(text), clusters, "forward {text:?}");
        assert_eq!(&backward(text), clusters, "backward {text:?}");
        assert_eq!(&mixed(text, &mut rng), clusters, "mixed {text:?}");
        assert_eq!(grapheme_count(text), clusters.len(), "count {text:?}");
        assert_eq!(slow_clusters(text), *clusters, "slow {text:?}");
    }
}

// ---- A slow, rule-by-rule version to compare with -------------------------------------

/// The clusters of `text` by deciding each position separately, looking back over the whole
/// text before it for each rule as UAX #29 writes it. Quadratic; for tests only.
fn slow_clusters(text: &str) -> Vec<String> {
    use Class::*;
    let chars: Vec<char> = text.chars().collect();
    let classes: Vec<Class> = chars.iter().map(|&c| class_of_slow(c)).collect();
    let is_extend = |c: Class| matches!(c, Extend | ExtendIncb | Linker);
    let is_incb_extend = |c: Class| matches!(c, ExtendIncb | Zwj);
    let breaks = |i: usize| -> bool {
        let (p, n) = (classes[i - 1], classes[i]);
        if p == Cr && n == Lf {
            return false; // GB3
        }
        if matches!(p, Cr | Lf | Control) || matches!(n, Cr | Lf | Control) {
            return true; // GB4, GB5
        }
        if p == L && matches!(n, L | V | Lv | Lvt) {
            return false; // GB6
        }
        if matches!(p, Lv | V) && matches!(n, V | T) {
            return false; // GB7
        }
        if matches!(p, Lvt | T) && n == T {
            return false; // GB8
        }
        if is_extend(n) || n == Zwj || n == SpacingMark || p == Prepend {
            return false; // GB9, GB9a, GB9b
        }
        if n == Consonant {
            // GB9c: Consonant [Extend Linker]* Linker [Extend Linker]* × Consonant
            let mut j = i;
            let mut linker = false;
            while j > 0 && (is_incb_extend(classes[j - 1]) || classes[j - 1] == Linker) {
                linker |= classes[j - 1] == Linker;
                j -= 1;
            }
            if linker && j > 0 && classes[j - 1] == Consonant {
                return false;
            }
        }
        if p == Zwj && n == Pictographic {
            // GB11: ExtPict Extend* ZWJ × ExtPict
            let mut j = i - 1;
            while j > 0 && is_extend(classes[j - 1]) {
                j -= 1;
            }
            if j > 0 && classes[j - 1] == Pictographic {
                return false;
            }
        }
        if p == RegionalIndicator && n == RegionalIndicator {
            // GB12, GB13: an odd number of RI before
            let count = classes[..i]
                .iter()
                .rev()
                .take_while(|&&c| c == RegionalIndicator)
                .count();
            if count % 2 == 1 {
                return false;
            }
        }
        true // GB999
    };
    let mut out = Vec::new();
    let mut current = String::new();
    for (i, &c) in chars.iter().enumerate() {
        if i > 0 && breaks(i) {
            out.push(std::mem::take(&mut current));
        }
        current.push(c);
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

// ---- The table -------------------------------------------------------------------------

#[test]
fn the_table_is_sorted_disjoint_and_without_other() {
    for pair in CLASS_RANGES.windows(2) {
        assert!(pair[0].0 <= pair[0].1 && pair[0].1 < pair[1].0, "{pair:?}");
    }
    for &(lo, hi, class) in &CLASS_RANGES {
        assert!(lo <= hi && hi <= 0x10FFFF);
        assert_ne!(class, Class::Other);
    }
}

#[test]
fn the_fast_lookup_agrees_with_the_slow_one() {
    for cp in 0..0x800u32 {
        if let Some(c) = char::from_u32(cp) {
            assert_eq!(class_of(c), class_of_slow(c), "U+{cp:04X}");
        }
    }
    for &(lo, hi, _) in &CLASS_RANGES {
        for cp in [lo.saturating_sub(1), lo, hi, hi + 1] {
            if let Some(c) = char::from_u32(cp) {
                assert_eq!(class_of(c), class_of_slow(c), "U+{cp:04X}");
            }
        }
    }
    let mut rng = Rng::new(5);
    for _ in 0..20_000 {
        if let Some(c) = char::from_u32(rng.below(0x110000) as u32) {
            assert_eq!(class_of(c), class_of_slow(c));
        }
    }
}

#[test]
fn known_classes() {
    assert_eq!(class_of('\r'), Class::Cr);
    assert_eq!(class_of('\n'), Class::Lf);
    assert_eq!(class_of('\u{301}'), Class::ExtendIncb);
    assert_eq!(class_of('\u{94D}'), Class::Linker);
    assert_eq!(class_of('\u{915}'), Class::Consonant);
    assert_eq!(class_of('\u{200D}'), Class::Zwj);
    assert_eq!(class_of('\u{200C}'), Class::Extend);
    assert_eq!(class_of('\u{1F1EB}'), Class::RegionalIndicator);
    assert_eq!(class_of('\u{1F600}'), Class::Pictographic);
    assert_eq!(class_of('\u{AC00}'), Class::Lv);
    assert_eq!(class_of('\u{AC01}'), Class::Lvt);
    assert_eq!(class_of('\u{903}'), Class::SpacingMark);
    assert_eq!(class_of('\u{600}'), Class::Prepend);
    assert_eq!(class_of('a'), Class::Other);
    assert_eq!(class_of('\u{10FFFF}'), Class::Other);
}

// ---- Examples ---------------------------------------------------------------------------

#[test]
fn examples_from_the_documents() {
    // implementation-guide.md 6.10 and library.md 3: an accented letter or an emoji
    // sequence is one character; reverse keeps an accented letter whole.
    assert_eq!(grapheme_count("e\u{301}"), 1);
    assert_eq!(grapheme_count("café"), 4);
    assert_eq!(grapheme_count("cafe\u{301}"), 4);
    let reversed: String = graphemes("ae\u{301}b").rev().collect();
    assert_eq!(reversed, "be\u{301}a");
    // A family: man ZWJ woman ZWJ girl.
    assert_eq!(
        grapheme_count("\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}"),
        1
    );
    // library.md 3: upper("ß") is "SS".
    assert_eq!(to_upper("ß"), "SS");
    assert_eq!(to_lower("SS"), "ss");
}

#[test]
fn more_examples() {
    assert_eq!(forward(""), Vec::<&str>::new());
    assert_eq!(backward(""), Vec::<&str>::new());
    assert_eq!(grapheme_count(""), 0);
    assert_eq!(forward("\r\n\n"), ["\r\n", "\n"]);
    // Flags pair up: FR, then a lone F.
    assert_eq!(
        forward("\u{1F1EB}\u{1F1F7}\u{1F1EB}"),
        ["\u{1F1EB}\u{1F1F7}", "\u{1F1EB}"]
    );
    // A Devanagari conjunct: KA VIRAMA SSA is one character (GB9c), KA SSA is two.
    assert_eq!(grapheme_count("\u{915}\u{94D}\u{937}"), 1);
    assert_eq!(grapheme_count("\u{915}\u{937}"), 2);
    // Hangul jamo L V T is one syllable.
    assert_eq!(grapheme_count("\u{1100}\u{1161}\u{11A8}"), 1);
    // A thumbs-up with a skin tone.
    assert_eq!(grapheme_count("\u{1F44D}\u{1F3FD}"), 1);
    // ZWJ after a letter does not join the next pictograph.
    assert_eq!(grapheme_count("a\u{200D}\u{1F600}"), 2);
    // Two Prepend code points between two others.
    assert_eq!(forward(" \u{600}\u{600} "), [" ", "\u{600}\u{600} "]);
    assert_eq!(forward("\u{600}  "), ["\u{600} ", " "]);
}

#[test]
fn case_mapping() {
    assert_eq!(to_upper("straße"), "STRASSE");
    assert_eq!(to_upper("ﬁ"), "FI");
    assert_eq!(to_upper("ŉ"), "ʼN");
    // No Turkish rules: i is I, and İ lowers to i with a combining dot.
    assert_eq!(to_upper("i"), "I");
    assert_eq!(to_lower("I"), "i");
    assert_eq!(to_lower("İ"), "i\u{307}");
    // Final sigma is part of the full mapping, not a language rule.
    assert_eq!(to_lower("ΟΔΟΣ"), "οδος");
    assert_eq!(to_upper(""), "");
    assert_eq!(to_upper("123 ✓"), "123 ✓");
}

#[test]
fn the_standard_librarys_unicode_is_ours() {
    let (major, minor, update) = char::UNICODE_VERSION;
    assert_eq!(format!("{major}.{minor}"), UNICODE_VERSION);
    assert_eq!(update, 0);
}

#[test]
fn control_characters() {
    for cp in 0..=0x10FFu32 {
        let c = char::from_u32(cp).unwrap();
        let expected = cp <= 0x1F || (0x7F..=0x9F).contains(&cp);
        assert_eq!(is_control(c), expected, "U+{cp:04X}");
    }
    assert!(!is_control('\u{10FFFF}'));
}

// ---- Properties -------------------------------------------------------------------------

/// Code points from every class, so that random texts meet every rule.
const POOL: &[char] = &[
    'a',
    ' ',
    '\r',
    '\n',
    '\t',
    '\u{0}',
    '\u{7F}',
    '\u{AD}',
    '\u{301}',
    '\u{308}',
    '\u{200C}',
    '\u{200D}',
    '\u{903}',
    '\u{600}',
    '\u{1100}',
    '\u{1161}',
    '\u{11A8}',
    '\u{AC00}',
    '\u{AC01}',
    '\u{1F1EB}',
    '\u{1F1F7}',
    '\u{1F600}',
    '\u{1F468}',
    '\u{2764}',
    '\u{1F3FD}',
    '\u{915}',
    '\u{937}',
    '\u{94D}',
    '\u{93C}',
    '\u{9CD}',
    '\u{995}',
    '\u{17D2}',
    '\u{E0020}',
    '\u{FE0F}',
];

fn random_text(rng: &mut Rng) -> String {
    let len = rng.index(24);
    let mut text = String::new();
    for _ in 0..len {
        match rng.below(10) {
            0 => {
                if let Some(c) = char::from_u32(rng.below(0x110000) as u32) {
                    text.push(c);
                }
            }
            1 => {
                let bytes: Vec<u8> = (0..rng.index(8)).map(|_| rng.below(256) as u8).collect();
                text.push_str(&String::from_utf8_lossy(&bytes));
            }
            _ => text.push(*rng.pick(POOL)),
        }
    }
    text
}

#[test]
fn clusters_rebuild_the_text_and_agree_every_way() {
    property("grapheme laws", 0x0715, 4000, |rng| {
        let text = random_text(rng);
        let fwd = forward(&text);
        if fwd.concat() != text {
            return Err(format!("{text:?}: clusters {fwd:?} do not rebuild it"));
        }
        if fwd.iter().any(|g| g.is_empty()) {
            return Err(format!("{text:?}: an empty cluster"));
        }
        if backward(&text) != fwd {
            return Err(format!("{text:?}: backward differs"));
        }
        if mixed(&text, rng) != fwd {
            return Err(format!("{text:?}: mixed order differs"));
        }
        if slow_clusters(&text) != fwd {
            return Err(format!(
                "{text:?}: {fwd:?} but the slow version gives {:?}",
                slow_clusters(&text)
            ));
        }
        if grapheme_count(&text) != fwd.len() {
            return Err(format!("{text:?}: count differs"));
        }
        Ok(())
    });
}

#[test]
fn long_hostile_runs() {
    let n = 100_000;
    // Combining marks on one letter: one character.
    let marks: String = std::iter::once('a')
        .chain(std::iter::repeat_n('\u{301}', n))
        .collect();
    assert_eq!(grapheme_count(&marks), 1);
    assert_eq!(graphemes(&marks).rev().count(), 1);
    // Marks with nothing before them: still one cluster.
    let bare: String = std::iter::repeat_n('\u{301}', n).collect();
    assert_eq!(grapheme_count(&bare), 1);
    // Regional indicators pair up.
    let flags: String = std::iter::repeat_n('\u{1F1EB}', n + 1).collect();
    assert_eq!(grapheme_count(&flags), n / 2 + 1);
    assert_eq!(backward(&flags), forward(&flags));
    // A ZWJ chain of pictographs is one character.
    let mut chain = String::from("\u{1F600}");
    for _ in 0..n {
        chain.push_str("\u{200D}\u{1F600}");
    }
    assert_eq!(grapheme_count(&chain), 1);
    assert_eq!(graphemes(&chain).next_back(), Some(chain.as_str()));
    // A long conjunct.
    let mut conjunct = String::from("\u{915}");
    for _ in 0..n {
        conjunct.push_str("\u{94D}\u{937}");
    }
    assert_eq!(grapheme_count(&conjunct), 1);
    // Many short clusters, from the back.
    let plain = "ab".repeat(n);
    assert_eq!(graphemes(&plain).rev().count(), 2 * n);
}
