//! The observation: 512 anonymous bits, the mind's whole sensory input.
//!
//! Layout:
//!
//! | region | bits | set by |
//! |--------|------|--------|
//! | world bits | `0..447` (words 0..=6) | the world, in `World::observe` |
//! | action bits | `448..511` (word 7) | the mind, per candidate action |
//!
//! The world bits are **anonymous**: the mind does not know what they mean,
//! and that is the point. Understanding is discovered structure over
//! anonymous bits, not a schema handed down by the world's author.
//!
//! The action bits are written by the mind for each candidate action from the
//! world's stable `action_tag` (bits `448..479`) and the legal action count
//! (bits `480..495`). Bits `496..511` stay zero. Conjunctions that span the
//! two regions are the mind's policy knowledge: "when the world looks like
//! this, take that action".

use core::fmt;

/// Observation words. 512 bits total.
pub const OBS_WORDS: usize = 8;

/// Total observation bits.
pub const OBS_BITS: usize = OBS_WORDS * 64;

/// Bits the world may set (7 full words).
pub const WORLD_BITS: usize = 7 * 64;

/// First action bit. Word 7 belongs to the mind.
pub const ACTION_BASE: usize = WORLD_BITS;

/// Number of action bits (the whole of word 7).
pub const ACTION_BITS: usize = OBS_BITS - WORLD_BITS;

/// One observation: 512 bits, world bits first, action bits last.
///
/// The zero observation has no set bits. Two observations compare bitwise.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Obs {
    pub words: [u64; OBS_WORDS],
}

impl Obs {
    /// The all-zero observation.
    pub const ZERO: Obs = Obs {
        words: [0; OBS_WORDS],
    };

    /// Set bit `i` (no effect when `i` is out of range).
    pub fn set(&mut self, i: usize) {
        if i < OBS_BITS {
            self.words[i / 64] |= 1u64 << (i % 64);
        }
    }

    /// Read bit `i` (false when out of range).
    pub fn get(&self, i: usize) -> bool {
        i < OBS_BITS && (self.words[i / 64] >> (i % 64)) & 1 == 1
    }

    /// Clear the action region (word 7), making room for fresh action bits.
    pub fn clear_action(&mut self) {
        self.words[7] = 0;
    }

    /// Write the action region from a tag and the legal action count.
    ///
    /// Bits `448..479` carry the 32-bit tag, bits `480..495` the count.
    pub fn write_action(&mut self, tag: u32, count: u16) {
        self.words[7] = 0;
        self.words[7] |= u64::from(tag);
        self.words[7] |= u64::from(count) << 32;
    }

    /// The action tag held in the action region.
    pub const fn action_tag(&self) -> u32 {
        self.words[7] as u32
    }

    /// Count of set bits over the whole observation.
    pub fn popcount(&self) -> u32 {
        self.words.iter().map(|w| w.count_ones()).sum()
    }

    /// Count of set bits in the world region only.
    pub fn world_popcount(&self) -> u32 {
        self.words[..7].iter().map(|w| w.count_ones()).sum()
    }

    /// Indices of set bits, in increasing order.
    pub fn set_bits(&self, out: &mut alloc::vec::Vec<usize>) {
        for (w, &word) in self.words.iter().enumerate() {
            let mut rest = word;
            while rest != 0 {
                let low = rest.trailing_zeros() as usize;
                out.push(w * 64 + low);
                rest &= rest - 1;
            }
        }
    }

    /// True when `(self & mask) == pattern` over the words of `mask`.
    ///
    /// This is concept activation: a concept is a conjunction of bit values,
    /// and it is active on an observation exactly when every masked bit of
    /// the observation equals the concept's pattern bit.
    pub fn matches(&self, mask: &Obs, pattern: &Obs) -> bool {
        for i in 0..OBS_WORDS {
            if (self.words[i] & mask.words[i]) != pattern.words[i] {
                return false;
            }
        }
        true
    }

    /// The word at `i` (0 when out of range).
    pub const fn word(&self, i: usize) -> u64 {
        if i < OBS_WORDS {
            self.words[i]
        } else {
            0
        }
    }

    /// Lowercase hex of the 512 bits, 16 characters per word, word 7 first:
    /// bit 0 of word 0 is the last character of the string.
    pub fn to_hex(&self) -> alloc::string::String {
        let mut out = alloc::string::String::with_capacity(OBS_WORDS * 16);
        for w in self.words.iter().rev() {
            push_hex_u64(&mut out, *w);
        }
        out
    }
}

impl fmt::LowerHex for Obs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

fn push_hex_u64(out: &mut alloc::string::String, v: u64) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    for j in (0..16).rev() {
        let nib = ((v >> (4 * j)) & 0xf) as usize;
        out.push(HEX[nib] as char);
    }
}

#[cfg(test)]
mod tests {
    use super::{Obs, ACTION_BASE, OBS_BITS, WORLD_BITS};

    #[test]
    fn bits_set_and_read_back() {
        let mut o = Obs::ZERO;
        o.set(0);
        o.set(WORLD_BITS - 1);
        o.set(ACTION_BASE);
        o.set(OBS_BITS - 1);
        assert!(o.get(0));
        assert!(o.get(WORLD_BITS - 1));
        assert!(o.get(ACTION_BASE));
        assert!(o.get(OBS_BITS - 1));
        assert!(!o.get(1));
        assert!(!o.get(OBS_BITS));
        assert_eq!(o.popcount(), 4);
    }

    #[test]
    fn out_of_range_bits_are_ignored() {
        let mut o = Obs::ZERO;
        o.set(OBS_BITS);
        o.set(9999);
        assert_eq!(o.popcount(), 0);
        assert!(!o.get(OBS_BITS));
    }

    #[test]
    fn action_region_round_trips() {
        let mut o = Obs::ZERO;
        o.write_action(0xDEAD_BEEF, 35);
        assert_eq!(o.action_tag(), 0xDEAD_BEEF);
        assert!(o.get(ACTION_BASE));
        // The count lives in bits 32..47 of word 7.
        assert_eq!((o.words[7] >> 32) as u16, 35);
        // Clearing must zero the whole word.
        o.clear_action();
        assert_eq!(o.words[7], 0);
    }

    #[test]
    fn set_bits_are_in_increasing_order() {
        let mut o = Obs::ZERO;
        o.set(70);
        o.set(3);
        o.set(511);
        let mut v = alloc::vec::Vec::new();
        o.set_bits(&mut v);
        assert_eq!(v, [3, 70, 511]);
    }

    #[test]
    fn matches_tests_masked_equality() {
        let mut mask = Obs::ZERO;
        mask.set(4);
        mask.set(200);
        let mut pattern = Obs::ZERO;
        pattern.set(4); // bit 4 must be 1, bit 200 must be 0
        let mut o = Obs::ZERO;
        o.set(4);
        o.set(9);
        assert!(o.matches(&mask, &pattern));
        o.set(200);
        assert!(!o.matches(&mask, &pattern));
    }

    #[test]
    fn hex_is_word_zero_last() {
        let mut o = Obs::ZERO;
        o.set(0); // lowest bit of the highest word (words are reversed)
        assert_eq!(o.to_hex().len(), 128);
        assert!(o.to_hex().ends_with("0000000000000001"));
    }
}
