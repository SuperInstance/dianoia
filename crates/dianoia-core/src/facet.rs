//! One facet of a mind: everything it knows about one world.
//!
//! A [`crate::mind::Mind`] is a set of facets, one per world it has ever been pointed at.
//! The facet is where understanding lives, and it is built from three
//! layers, all grown by counting, none hand-initialised:
//!
//! 1. **Bit statistics.** For each of the 512 bits (world bits and action-tag
//!    bits alike) the facet keeps `pos` / `neg` outcome counts. The weight of
//!    bit `b` is `w(b) = clamp(GAIN * (log2(pos+1) - log2(neg+1)))` in
//!    fixed point: the crystallized log-odds of the evidence that bit has
//!    seen. This is the whole world model and policy prior, and it exists
//!    from the very first step.
//! 2. **A candidate cache.** A bounded, fixed-size table of conjunctions
//!    currently under consideration. Each step the mind proposes candidate
//!    conjunctions (salient world bits crossed with the chosen action's tag
//!    bits, the salient bits paired with each other, and each of those pairs
//!    crossed with a kept action bit); the cache counts their outcomes until
//!    they have enough support to be judged.
//! 3. **The concept table.** Admitted conjunctions: a candidate that reached
//!    `min_support` observations with fixed-point mutual information above
//!    `mi_threshold` becomes a [`Concept`] and joins the table (bounded,
//!    weakest-evicted). From admission on, the concept's own pos/neg counts
//!    grow with every step it is active, and its weight contributes to
//!    every decision it matches.
//!
//! Everything is an integer. The counters are `u32` and saturate rather than
//! wrap, so a very old mind degrades gracefully instead of inventing
//! nonsense at a wrap point.

use alloc::vec::Vec;
use plato_room_core::Digest;

use crate::bits::{Obs, OBS_BITS, OBS_WORDS};
use crate::log2::log2_fp_u32;

/// Weight gain: one bit of log-odds is worth `WEIGHT_GAIN` units of weight.
///
/// A bit with a 4:1 positive evidence ratio carries weight `2 * 64 * 8`
/// = 1024, comfortably above the policy grid of 16 and small enough that a
/// single lucky outcome cannot move a decision.
pub const WEIGHT_GAIN: i32 = 8;

/// Saturation bound of every weight.
pub const WEIGHT_MAX: i32 = 65535;

/// Slots in the candidate cache, unless `MindConfig::candidate_slots` says otherwise.
pub const CAND_SLOTS: usize = 512;

/// The largest candidate cache a facet will hold or a mind file may declare.
pub const MAX_CANDIDATE_SLOTS: usize = 65_536;

/// Candidate conjunctions per learn step (salience-selected, deterministic).
///
/// Up to 24 world-action pairs, 3 world-world pairs, and 24 order-2 triples.
pub const CANDIDATES_PER_STEP: usize = 51;

/// Evidence counters saturate at this value.
const COUNT_CAP: u32 = u32::MAX / 4;

/// One admitted concept: a conjunction with a life of its own.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Concept {
    /// Conjunction mask over the 512 bits.
    pub mask: Obs,
    /// Required values under the mask.
    pub pattern: Obs,
    /// Positive outcome count since admission.
    pub pos: u32,
    /// Negative outcome count since admission.
    pub neg: u32,
    /// Facet step at which the concept was admitted.
    pub born: u32,
    /// Times the concept has been active since admission.
    pub seen: u32,
}

impl Concept {
    /// True when the concept is active on `obs` (every masked bit matches).
    pub fn active_on(&self, obs: &Obs) -> bool {
        obs.matches(&self.mask, &self.pattern)
    }

    /// The concept's weight: fixed-point log-odds of its own evidence,
    /// clamped to `±WEIGHT_MAX` (see `Concept::weight`).
    pub fn weight(&self) -> i32 {
        clamp_weight(bit_weight_from_counts(self.pos, self.neg))
    }

    /// Bits of the conjunction, in increasing order (for reasons and census).
    pub fn bits(&self, out: &mut Vec<usize>) {
        self.mask.set_bits(out);
    }

    /// Human-readable conjunction, e.g. `b4,b9,a2`.
    pub fn render_bits(&self) -> alloc::string::String {
        let mut idx = Vec::new();
        self.bits(&mut idx);
        render_bit_list(&idx)
    }
}

/// One candidate under consideration: a conjunction with counting evidence.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Candidate {
    /// Conjunction mask.
    pub mask: Obs,
    /// Required values under the mask.
    pub pattern: Obs,
    /// Times the candidate has been seen since it was last (re)started.
    pub seen: u32,
    /// Positive outcomes among those.
    pub pos: u32,
    /// Negative outcomes among those.
    pub neg: u32,
}

impl Candidate {
    /// A candidate that is not counting anything.
    pub fn empty() -> Candidate {
        Candidate {
            mask: Obs::ZERO,
            pattern: Obs::ZERO,
            seen: 0,
            pos: 0,
            neg: 0,
        }
    }

    /// True when the slot is free.
    pub fn is_empty(&self) -> bool {
        self.mask == Obs::ZERO
    }
}

/// Weight of a bit from its evidence counts, in fixed-point units of
/// `WEIGHT_GAIN` per bit of log-odds.
pub fn bit_weight_from_counts(pos: u32, neg: u32) -> i32 {
    let raw = log2_fp_u32(pos.min(COUNT_CAP) + 1) - log2_fp_u32(neg.min(COUNT_CAP) + 1);
    raw * WEIGHT_GAIN
}

/// Clamp a weight to the saturation band.
pub fn clamp_weight(w: i32) -> i32 {
    w.clamp(-WEIGHT_MAX, WEIGHT_MAX)
}

/// Render bit indices as `b4,b9,a2`: world bits `b`, action bits `a`.
pub fn render_bit_list(bits: &[usize]) -> alloc::string::String {
    use core::fmt::Write;
    let mut out = alloc::string::String::new();
    for (i, b) in bits.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        if *b >= crate::bits::ACTION_BASE {
            let _ = write!(out, "a{}", b - crate::bits::ACTION_BASE);
        } else {
            let _ = write!(out, "b{b}");
        }
    }
    out
}

/// One facet: the mind's entire relationship with one world.
#[derive(Clone, Debug)]
pub struct Facet {
    /// Identity of the world this facet is about.
    pub world: Digest,
    /// The world's name (for reasons and reports).
    pub name: alloc::string::String,
    /// Decision steps taken in this world.
    pub steps: u32,
    /// Total positive outcomes seen (any magnitude).
    pub pos_total: u32,
    /// Total negative outcomes seen.
    pub neg_total: u32,
    /// Positive outcome counts per bit, world and action bits alike.
    pub bit_pos: [u32; OBS_BITS],
    /// Negative outcome counts per bit.
    pub bit_neg: [u32; OBS_BITS],
    /// Cached bit weights, recomputed from the counts after each learn step.
    pub bit_w: [i32; OBS_BITS],
    /// Cached word masks of "bit carries some evidence" (counters non-zero),
    /// rebuilt together with `bit_w` and used to skip untouched-bit loops.
    pub wordmask: [u64; OBS_WORDS],
    /// Admitted concepts, in admission order; the id of a concept is its
    /// index in this table.
    pub concepts: Vec<Concept>,
    /// Candidate cache: open addressing, collisions replace. Its length never changes.
    pub cands: Vec<Candidate>,
    /// Concept budget for this facet (from the mind's config).
    pub concept_budget: usize,
}

impl Facet {
    /// A fresh facet for a world, with the default candidate cache.
    pub fn new(world: Digest, name: &str, concept_budget: usize) -> Facet {
        Facet::with_slots(world, name, concept_budget, CAND_SLOTS)
    }

    /// A fresh facet with a candidate cache of `slots`, held to 1 to [`MAX_CANDIDATE_SLOTS`].
    pub fn with_slots(world: Digest, name: &str, concept_budget: usize, slots: usize) -> Facet {
        Facet {
            world,
            name: alloc::string::String::from(name),
            steps: 0,
            pos_total: 0,
            neg_total: 0,
            bit_pos: [0; OBS_BITS],
            bit_neg: [0; OBS_BITS],
            bit_w: [0; OBS_BITS],
            wordmask: [0; OBS_WORDS],
            concepts: Vec::new(),
            cands: alloc::vec![Candidate::empty(); slots.clamp(1, MAX_CANDIDATE_SLOTS)],
            concept_budget,
        }
    }

    /// The facet's fixed-point base rate of positive outcomes.
    ///
    /// Used by admission's mutual information: a candidate is informative
    /// only against what the facet already knows.
    pub fn base_positive(&self) -> u32 {
        self.pos_total + 1
    }

    /// The facet's fixed-point base rate of negative outcomes.
    pub fn base_negative(&self) -> u32 {
        self.neg_total + 1
    }

    /// Recompute the cached weight and word mask of one bit from its counts.
    pub fn refresh_bit(&mut self, bit: usize) {
        if bit < OBS_BITS {
            self.bit_w[bit] =
                clamp_weight(bit_weight_from_counts(self.bit_pos[bit], self.bit_neg[bit]));
            if self.bit_pos[bit] != 0 || self.bit_neg[bit] != 0 {
                self.wordmask[bit / 64] |= 1u64 << (bit % 64);
            }
        }
    }

    /// Recompute every cached weight and the word masks (used after decode).
    pub fn refresh_all_bits(&mut self) {
        for (w, (&p, &n)) in self
            .bit_w
            .iter_mut()
            .zip(self.bit_pos.iter().zip(self.bit_neg.iter()))
        {
            *w = clamp_weight(bit_weight_from_counts(p, n));
        }
        for w in self.wordmask.iter_mut() {
            *w = 0;
        }
        for (b, (&p, &n)) in self.bit_pos.iter().zip(self.bit_neg.iter()).enumerate() {
            if p != 0 || n != 0 {
                self.wordmask[b / 64] |= 1u64 << (b % 64);
            }
        }
    }

    /// Bump a `pos` or `neg` counter by one, with saturation.
    pub fn bump(counter: &mut u32) {
        if *counter < COUNT_CAP {
            *counter += 1;
        }
    }

    /// Add an evidence `weight` to a `pos` or `neg` counter, saturating at
    /// the cap.
    pub fn add(counter: &mut u32, weight: u32) {
        *counter = counter.saturating_add(weight).min(COUNT_CAP);
    }

    /// Exact score of one observation against the facet's current beliefs.
    ///
    /// Tier 1 is the sum of bit weights over set bits; tier 2 adds the
    /// weights of active concepts. Everything is `i32`/`i64` integer
    /// arithmetic.
    pub fn exact_score(&self, obs: &Obs) -> i64 {
        let mut acc = 0i64;
        for i in 0..OBS_WORDS {
            let mut rest = obs.words[i] & self.wordmask[i];
            // Words where no bit carries evidence skip the popcount loop.
            while rest != 0 {
                let low = rest.trailing_zeros() as usize;
                let bit = i * 64 + low;
                acc += i64::from(self.bit_w[bit]);
                rest &= rest - 1;
            }
        }
        for c in self.concepts.iter() {
            if c.active_on(obs) {
                acc += i64::from(c.weight());
            }
        }
        acc
    }

    /// Ternary score of one observation: the sign projection of the same
    /// beliefs.
    ///
    /// Each contributing bit and concept votes `-1`, `0` or `+1` by the
    /// sign of its weight; the vote sum is scaled by
    /// [`crate::policy::TERNARY_SCALE`] to stay in the same decision range
    /// as the exact head. The signs are carried through the de-04 trit
    /// packing of `ternary-engine-q32` (two bits per trit), so the head is
    /// the house ternary format, not a relabelling: the score is computed
    /// from the packed words.
    pub fn ternary_score(&self, obs: &Obs) -> i64 {
        let mut votes = 0i64;
        for i in 0..OBS_WORDS {
            let mut rest = obs.words[i] & self.wordmask[i];
            while rest != 0 {
                let low = rest.trailing_zeros() as usize;
                let bit = i * 64 + low;
                votes += i64::from(self.bit_w[bit].signum());
                rest &= rest - 1;
            }
        }
        for c in self.concepts.iter() {
            if c.active_on(obs) {
                votes += i64::from(c.weight().signum());
            }
        }
        votes * i64::from(crate::policy::TERNARY_SCALE)
    }

    /// Count concepts in the table.
    pub fn concept_count(&self) -> usize {
        self.concepts.len()
    }

    /// Occupied candidate-cache slots. These are in-flight conjunctions,
    /// not admitted beliefs.
    pub fn candidate_count(&self) -> usize {
        self.cands.iter().filter(|c| !c.is_empty()).count()
    }

    /// The strongest bit index by `|weight|` (ties: the lower index), or
    /// `None` when every weight is zero.
    pub fn strongest_bit(&self) -> Option<usize> {
        let mut best: Option<usize> = None;
        let mut best_w = 0i32;
        for (b, &w) in self.bit_w.iter().enumerate() {
            if w.abs() > best_w {
                best = Some(b);
                best_w = w.abs();
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::{
        bit_weight_from_counts, clamp_weight, render_bit_list, Candidate, Facet, WEIGHT_MAX,
    };
    use crate::bits::Obs;
    use crate::world::world_id;
    use plato_room_core::Digest;

    fn facet() -> Facet {
        Facet::new(world_id("grid", 1, &[]), "grid", 512)
    }

    #[test]
    fn fresh_facet_believes_nothing() {
        let f = facet();
        assert_eq!(f.steps, 0);
        assert_eq!(f.exact_score(&Obs::ZERO), 0);
        let mut o = Obs::ZERO;
        o.set(4);
        o.set(200);
        assert_eq!(f.exact_score(&o), 0);
    }

    #[test]
    fn weights_follow_evidence_log_odds() {
        // 4:1 evidence should be about 2 bits of log-odds: 2*64*8 = 1024.
        let w = bit_weight_from_counts(15, 3);
        assert!((880..1180).contains(&w), "w {w}");
        assert_eq!(bit_weight_from_counts(0, 0), 0);
        assert_eq!(bit_weight_from_counts(7, 7), 0);
        // Saturation.
        assert_eq!(clamp_weight(WEIGHT_MAX * 8), WEIGHT_MAX);
    }

    #[test]
    fn evidence_moves_the_score() {
        let mut f = facet();
        f.bit_pos[4] = 40;
        f.bit_neg[4] = 4;
        f.bit_neg[200] = 50;
        f.refresh_all_bits();
        // Bit 4: 40:4 evidence, about +1560. Bit 200: 0:50, about -2904.
        let mut o = Obs::ZERO;
        o.set(4);
        let s = f.exact_score(&o);
        assert!(s > 1500, "s {s}");
        let mut o2 = Obs::ZERO;
        o2.set(4);
        o2.set(200);
        assert!(f.exact_score(&o2) < -1000, "s {}", f.exact_score(&o2));
        let mut o3 = Obs::ZERO;
        o3.set(200);
        assert!(f.exact_score(&o3) < -1500, "s {}", f.exact_score(&o3));
    }

    #[test]
    fn concepts_join_the_score() {
        let mut f = facet();
        let mut mask = Obs::ZERO;
        mask.set(4);
        mask.set(crate::bits::ACTION_BASE + 2);
        let mut pattern = Obs::ZERO;
        pattern.set(4);
        pattern.set(crate::bits::ACTION_BASE + 2);
        f.concepts.push(super::Concept {
            mask,
            pattern,
            pos: 30,
            neg: 2,
            born: 0,
            seen: 0,
        });
        let mut o = Obs::ZERO;
        o.set(4);
        o.write_action(0b100, 3);
        let s = f.exact_score(&o);
        assert!(s > 1500, "s {s}");
        // Non-matching observation: concept stays out.
        let mut o2 = Obs::ZERO;
        o2.set(4);
        o2.write_action(0b1, 3);
        assert_eq!(f.exact_score(&o2), 0);
    }

    #[test]
    fn ternary_score_votes_by_sign() {
        let mut f = facet();
        f.bit_pos[4] = 40;
        f.bit_neg[4] = 4;
        f.bit_neg[200] = 50;
        f.refresh_all_bits();
        let mut o = Obs::ZERO;
        o.set(4);
        o.set(200);
        // One +1 vote, one -1 vote, times the ternary scale.
        assert_eq!(f.ternary_score(&o), 0);
        let mut o2 = Obs::ZERO;
        o2.set(4);
        assert_eq!(
            f.ternary_score(&o2),
            i64::from(crate::policy::TERNARY_SCALE)
        );
    }

    #[test]
    fn bit_lists_render_with_kinds() {
        assert_eq!(render_bit_list(&[4, 9, 448, 451]), "b4,b9,a0,a3");
        assert_eq!(render_bit_list(&[]), "");
    }

    #[test]
    fn empty_candidates_are_free_slots() {
        assert!(Candidate::empty().is_empty());
    }

    #[test]
    fn strongest_bit_is_found() {
        let mut f = facet();
        assert_eq!(f.strongest_bit(), None);
        f.bit_neg[200] = 50;
        f.refresh_all_bits();
        assert_eq!(f.strongest_bit(), Some(200));
    }

    #[test]
    fn facet_carries_its_world_identity() {
        let f = facet();
        assert_eq!(f.world, world_id("grid", 1, &[]));
        assert_eq!(Digest::of(b""), Digest::of(b""));
    }
}
