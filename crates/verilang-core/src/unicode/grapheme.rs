//! Extended grapheme clusters by the rules of UAX #29 (Unicode 17.0), over the generated
//! table in `tables.rs`.
//!
//! The rules look at the class of the code point before a position and of the one after it,
//! plus three facts about the text before: how many regional indicators end there (GB12,
//! GB13), whether it ends in `Extended_Pictographic Extend* ZWJ` (GB11), and whether it ends
//! in `InCB=Consonant [InCB=Extend InCB=Linker]* InCB=Linker [InCB=Extend InCB=Linker]*`
//! (GB9c). None of the three can reach back across a boundary, so the scan starts afresh at
//! each boundary and forward iteration is linear.

use super::tables::CLASS_RANGES;

/// The class of a code point: its Grapheme_Cluster_Break value, refined by the
/// Indic_Conjunct_Break and Extended_Pictographic properties where the rules need them.
/// The generator checks that the refinement is exact: every `InCB=Linker` code point is
/// `Extend`, every `InCB=Extend` code point is `Extend` or `ZWJ`, and every `ZWJ` is
/// `InCB=Extend`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Class {
    /// Any code point not named below.
    Other,
    /// U+000D.
    Cr,
    /// U+000A.
    Lf,
    /// Grapheme_Cluster_Break=Control.
    Control,
    /// Grapheme_Cluster_Break=Prepend.
    Prepend,
    /// Grapheme_Cluster_Break=SpacingMark.
    SpacingMark,
    /// Hangul leading consonant.
    L,
    /// Hangul vowel.
    V,
    /// Hangul trailing consonant.
    T,
    /// Hangul LV syllable.
    Lv,
    /// Hangul LVT syllable.
    Lvt,
    /// Grapheme_Cluster_Break=Regional_Indicator.
    RegionalIndicator,
    /// Extended_Pictographic (all such code points are Grapheme_Cluster_Break=Other).
    Pictographic,
    /// Indic_Conjunct_Break=Consonant (all such code points are Grapheme_Cluster_Break=Other).
    Consonant,
    /// Grapheme_Cluster_Break=Extend with Indic_Conjunct_Break=None.
    Extend,
    /// Grapheme_Cluster_Break=Extend with Indic_Conjunct_Break=Extend.
    ExtendIncb,
    /// Grapheme_Cluster_Break=Extend with Indic_Conjunct_Break=Linker.
    Linker,
    /// U+200D ZERO WIDTH JOINER (Indic_Conjunct_Break=Extend).
    Zwj,
}

/// The class of one code point.
pub(super) fn class_of(c: char) -> Class {
    let cp = u32::from(c);
    if cp < 0x80 {
        // ASCII without the table; a test checks this agrees with it.
        return match cp {
            0x0A => Class::Lf,
            0x0D => Class::Cr,
            0x00..=0x1F | 0x7F => Class::Control,
            _ => Class::Other,
        };
    }
    match CLASS_RANGES.binary_search_by(|&(lo, hi, _)| {
        if hi < cp {
            core::cmp::Ordering::Less
        } else if lo > cp {
            core::cmp::Ordering::Greater
        } else {
            core::cmp::Ordering::Equal
        }
    }) {
        Ok(at) => CLASS_RANGES
            .get(at)
            .map_or(Class::Other, |&(_, _, class)| class),
        Err(_) => Class::Other,
    }
}

/// The class of one code point by a plain walk over the whole table, for tests.
#[cfg(test)]
pub(super) fn class_of_slow(c: char) -> Class {
    let cp = u32::from(c);
    CLASS_RANGES
        .iter()
        .find(|&&(lo, hi, _)| lo <= cp && cp <= hi)
        .map_or(Class::Other, |&(_, _, class)| class)
}

/// Where GB9c stands in the text scanned so far.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Conjunct {
    /// The text does not end in the start of a conjunct.
    None,
    /// It ends in `Consonant [Extend Linker]*` with no linker yet.
    Consonant,
    /// It ends in `Consonant [Extend Linker]* Linker [Extend Linker]*`.
    Linked,
}

/// The facts about the text before a position that the rules need, besides the class of the
/// code point just before it.
#[derive(Clone, Copy)]
struct State {
    /// The class of the last code point scanned.
    prev: Class,
    /// Whether an odd number of regional indicators ends the text (GB12, GB13).
    odd_regional: bool,
    /// Whether the text ends in `Extended_Pictographic Extend*` (GB11, before the ZWJ).
    pictographic: bool,
    /// Whether the text ends in `Extended_Pictographic Extend* ZWJ` (GB11).
    pictographic_zwj: bool,
    /// GB9c.
    conjunct: Conjunct,
}

impl State {
    /// The state after the first code point of a cluster.
    fn start(class: Class) -> State {
        let mut state = State {
            prev: Class::Other,
            odd_regional: false,
            pictographic: false,
            pictographic_zwj: false,
            conjunct: Conjunct::None,
        };
        state.push(class);
        state
    }

    /// Whether there is a boundary between the text scanned so far and a code point of
    /// class `next`. The rules are tried in the order of UAX #29.
    fn breaks_before(&self, next: Class) -> bool {
        use Class::*;
        let prev = self.prev;
        match (prev, next) {
            // GB3
            (Cr, Lf) => false,
            // GB4, GB5
            (Cr | Lf | Control, _) | (_, Cr | Lf | Control) => true,
            // GB6
            (L, L | V | Lv | Lvt) => false,
            // GB7
            (Lv | V, V | T) => false,
            // GB8
            (Lvt | T, T) => false,
            // GB9, GB9a
            (_, Extend | ExtendIncb | Linker | Zwj | SpacingMark) => false,
            // GB9b
            (Prepend, _) => false,
            // GB9c
            (_, Consonant) if self.conjunct == Conjunct::Linked => false,
            // GB11
            (Zwj, Pictographic) if self.pictographic_zwj => false,
            // GB12, GB13
            (RegionalIndicator, RegionalIndicator) if self.odd_regional => false,
            // GB999
            _ => true,
        }
    }

    /// Adds a code point of class `class` to the text scanned so far.
    fn push(&mut self, class: Class) {
        use Class::*;
        self.odd_regional = class == RegionalIndicator && !self.odd_regional;
        let extend = matches!(class, Extend | ExtendIncb | Linker);
        self.pictographic_zwj = class == Zwj && self.pictographic;
        self.pictographic = class == Pictographic || (extend && self.pictographic);
        self.conjunct = match (class, self.conjunct) {
            (Consonant, _) => Conjunct::Consonant,
            (Linker, Conjunct::Consonant | Conjunct::Linked) => Conjunct::Linked,
            (ExtendIncb | Zwj, state) => state,
            _ => Conjunct::None,
        };
        self.prev = class;
    }
}

/// The byte length of the cluster that starts at the beginning of `text`; 0 when `text` is
/// empty.
fn first_cluster_len(text: &str) -> usize {
    let mut chars = text.char_indices();
    let Some((_, first)) = chars.next() else {
        return 0;
    };
    let mut state = State::start(class_of(first));
    for (at, c) in chars {
        let class = class_of(c);
        if state.breaks_before(class) {
            return at;
        }
        state.push(class);
    }
    text.len()
}

/// The extended grapheme clusters of a text, from both ends.
///
/// Forward iteration scans each cluster once. The first call from the back scans the part
/// not yet taken once, from its front, and keeps its boundaries; later calls from either end
/// use them. Each code point is therefore scanned at most twice, and no call is quadratic.
#[derive(Clone, Debug)]
pub struct Graphemes<'a> {
    /// Before iteration from the back: the part not yet taken. Afterwards: the part that was
    /// not yet taken when the boundaries were found.
    text: &'a str,
    /// Once iteration from the back has begun: the cluster boundaries of `text` as byte
    /// offsets, starting with 0 and ending with its length.
    bounds: Vec<usize>,
    /// The clusters not yet taken are those between `bounds[front]` and `bounds[back]`.
    front: usize,
    /// See `front`.
    back: usize,
    /// Whether `bounds` has been filled.
    scanned: bool,
}

impl<'a> Graphemes<'a> {
    /// The clusters of `text`.
    pub(super) fn new(text: &'a str) -> Graphemes<'a> {
        Graphemes {
            text,
            bounds: Vec::new(),
            front: 0,
            back: 0,
            scanned: false,
        }
    }

    /// Fills `bounds` by one scan of `text` from the front.
    fn scan(&mut self) {
        let mut bounds = vec![0];
        let mut at = 0;
        while let Some(tail) = self.text.get(at..) {
            let len = first_cluster_len(tail);
            if len == 0 {
                break;
            }
            at += len;
            bounds.push(at);
        }
        self.front = 0;
        self.back = bounds.len().saturating_sub(1);
        self.bounds = bounds;
        self.scanned = true;
    }

    /// The cluster between `bounds[i]` and `bounds[i + 1]`.
    fn cluster(&self, i: usize) -> Option<&'a str> {
        let lo = *self.bounds.get(i)?;
        let hi = *self.bounds.get(i.checked_add(1)?)?;
        self.text.get(lo..hi)
    }
}

impl<'a> Iterator for Graphemes<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<&'a str> {
        if !self.scanned {
            let len = first_cluster_len(self.text);
            let (cluster, rest) = self.text.split_at_checked(len)?;
            self.text = rest;
            return if cluster.is_empty() {
                None
            } else {
                Some(cluster)
            };
        }
        if self.front >= self.back {
            return None;
        }
        let cluster = self.cluster(self.front);
        self.front += 1;
        cluster
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        if self.scanned {
            let n = self.back.saturating_sub(self.front);
            (n, Some(n))
        } else if self.text.is_empty() {
            (0, Some(0))
        } else {
            (1, Some(self.text.len()))
        }
    }
}

impl<'a> DoubleEndedIterator for Graphemes<'a> {
    fn next_back(&mut self) -> Option<&'a str> {
        if !self.scanned {
            self.scan();
        }
        if self.front >= self.back {
            return None;
        }
        self.back -= 1;
        self.cluster(self.back)
    }
}

impl core::iter::FusedIterator for Graphemes<'_> {}
