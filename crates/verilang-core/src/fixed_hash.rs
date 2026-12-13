//! Leaf module: a hasher with a fixed seed, so that no order depends on the process. Imports nothing.
//!
//! The standard library's `RandomState` picks new keys in every process, and the algorithm of
//! `DefaultHasher` is unspecified, so the iteration order of a `HashMap` built with them can
//! change from run to run. [`FixedState`] always builds the same [`FixedHasher`]:
//!
//! - **Algorithm.** FNV-1a, 64 bits, over the bytes written: start from the offset basis
//!   `0xcbf2_9ce4_8422_2325`; for each byte, xor it in, then multiply by the prime
//!   `0x0000_0100_0000_01b3` (wrapping). `finish` then applies the 64-bit finaliser of
//!   MurmurHash3 (`fmix64`) so that the low bits, which a hash table uses first, depend on
//!   every byte.
//! - **Machine independence.** Integers are written as little-endian bytes, and `usize` and
//!   `isize` as 64-bit values, so the same keys give the same hashes on every machine.
//!
//! With the same toolchain, two maps that receive the same insertions in the same order
//! iterate in the same order, in every process and on every machine. The hash is not meant to
//! resist chosen collisions.

use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasher, Hasher};

/// The FNV-1a 64-bit offset basis.
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
/// The FNV-1a 64-bit prime.
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// A `HashMap` whose order depends only on its keys and the order they were inserted in.
/// Build one with `FixedHashMap::default()`.
pub type FixedHashMap<K, V> = HashMap<K, V, FixedState>;

/// A `HashSet` whose order depends only on its items and the order they were inserted in.
/// Build one with `FixedHashSet::default()`.
pub type FixedHashSet<K> = HashSet<K, FixedState>;

/// Builds [`FixedHasher`]s, all alike.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FixedState;

impl BuildHasher for FixedState {
    type Hasher = FixedHasher;

    fn build_hasher(&self) -> FixedHasher {
        FixedHasher::default()
    }
}

/// FNV-1a 64 with a final mix; see the module documentation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FixedHasher {
    /// The FNV-1a state.
    state: u64,
}

impl Default for FixedHasher {
    fn default() -> FixedHasher {
        FixedHasher { state: FNV_OFFSET }
    }
}

/// The 64-bit finaliser of MurmurHash3.
fn fmix64(mut z: u64) -> u64 {
    z ^= z >> 33;
    z = z.wrapping_mul(0xff51_afd7_ed55_8ccd);
    z ^= z >> 33;
    z = z.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    z ^ (z >> 33)
}

impl Hasher for FixedHasher {
    fn finish(&self) -> u64 {
        fmix64(self.state)
    }

    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.state ^= u64::from(byte);
            self.state = self.state.wrapping_mul(FNV_PRIME);
        }
    }

    fn write_u8(&mut self, i: u8) {
        self.write(&[i]);
    }

    fn write_u16(&mut self, i: u16) {
        self.write(&i.to_le_bytes());
    }

    fn write_u32(&mut self, i: u32) {
        self.write(&i.to_le_bytes());
    }

    fn write_u64(&mut self, i: u64) {
        self.write(&i.to_le_bytes());
    }

    fn write_u128(&mut self, i: u128) {
        self.write(&i.to_le_bytes());
    }

    fn write_usize(&mut self, i: usize) {
        self.write_u64(i as u64);
    }

    fn write_i8(&mut self, i: i8) {
        self.write(&i.to_le_bytes());
    }

    fn write_i16(&mut self, i: i16) {
        self.write(&i.to_le_bytes());
    }

    fn write_i32(&mut self, i: i32) {
        self.write(&i.to_le_bytes());
    }

    fn write_i64(&mut self, i: i64) {
        self.write(&i.to_le_bytes());
    }

    fn write_i128(&mut self, i: i128) {
        self.write(&i.to_le_bytes());
    }

    fn write_isize(&mut self, i: isize) {
        self.write_i64(i as i64);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::hash::Hash;

    fn fnv(bytes: &[u8]) -> u64 {
        let mut h = FixedHasher::default();
        h.write(bytes);
        h.state
    }

    fn hash_of<T: Hash>(value: &T) -> u64 {
        FixedState.hash_one(value)
    }

    #[test]
    fn fnv1a_known_answers() {
        // Published FNV-1a 64 test vectors.
        assert_eq!(fnv(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(fnv(b"foobar"), 0x8594_4171_f739_67e8);
    }

    #[test]
    fn finished_known_answers() {
        // Computed by an independent implementation of FNV-1a 64 followed by fmix64.
        let mut h = FixedHasher::default();
        h.write(b"");
        assert_eq!(h.finish(), KNOWN_EMPTY);
        let mut h = FixedHasher::default();
        h.write(b"foobar");
        assert_eq!(h.finish(), KNOWN_FOOBAR);
        // A u32 is written little-endian; a usize as 8 little-endian bytes.
        assert_eq!(hash_of(&0x0102_0304u32), {
            let mut h = FixedHasher::default();
            h.write(&[4, 3, 2, 1]);
            h.finish()
        });
        assert_eq!(hash_of(&7usize), hash_of(&7u64));
        assert_eq!(hash_of(&-7isize), hash_of(&-7i64));
        assert_eq!(fmix64(0), 0);
        assert_eq!(fmix64(1), KNOWN_FMIX_ONE);
    }

    const KNOWN_EMPTY: u64 = 0xefd0_1f60_ba99_2926;
    const KNOWN_FOOBAR: u64 = 0x2c22_1949_22d1_672b;
    const KNOWN_FMIX_ONE: u64 = 0xb456_bcfc_34c2_cb2c;

    #[test]
    fn hashing_is_the_same_every_time() {
        assert_eq!(hash_of(&"veri"), hash_of(&"veri"));
        assert_ne!(hash_of(&"veri"), hash_of(&"vera"));
        let state: FixedState = Default::default();
        assert_eq!(FixedState.build_hasher(), state.build_hasher());
        assert_eq!(state.build_hasher().finish(), KNOWN_EMPTY);
    }

    #[test]
    fn maps_built_alike_iterate_alike() {
        let build = || {
            let mut map: FixedHashMap<String, u32> = FixedHashMap::default();
            for i in 0..2000u32 {
                map.insert(format!("key{}", i.wrapping_mul(2_654_435_761) % 10_007), i);
            }
            for i in (0..2000u32).step_by(3) {
                map.remove(&format!("key{}", i.wrapping_mul(2_654_435_761) % 10_007));
            }
            map
        };
        let a: Vec<(String, u32)> = build().into_iter().collect();
        for _ in 0..5 {
            let b: Vec<(String, u32)> = build().into_iter().collect();
            assert_eq!(a, b);
        }
        let set_order = || {
            let mut set: FixedHashSet<u64> = FixedHashSet::default();
            for i in 0..1000u64 {
                set.insert(i.wrapping_mul(0x9E37_79B9_7F4A_7C15));
            }
            set.into_iter().collect::<Vec<_>>()
        };
        assert_eq!(set_order(), set_order());
    }
}
