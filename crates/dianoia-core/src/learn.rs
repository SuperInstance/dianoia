//! The growth engine: how a facet's understanding develops.
//!
//! Every decision is followed by one [`learn_step`] over the outcome, and
//! every episode end by one [`apply_terminal`] over the episode's
//! eligibility trace. Learning is **counting, nothing else**: no gradient,
//! no decay, no floating point, no randomness. The same experience always
//! grows the same mind.
//!
//! # The three kinds of counting
//!
//! 1. **Tier-1 evidence.** Every bit set in the decided observation (world
//!    bits and the chosen action's tag bits) has its `pos`/`neg` counters
//!    bumped by the outcome's sign. The bit's weight is later recomputed as
//!    its log-odds, so a bit's weight is a literal crystallization of the
//!    evidence it has seen.
//! 2. **Concept evidence.** Every concept active on the decided observation
//!    has its own counters bumped the same way.
//! 3. **Candidate evidence.** After the outcome, the mind proposes candidate
//!    conjunctions — the up-to-three most salient world bits crossed with
//!    up-to-eight set action bits, the salient bits paired with each other,
//!    and each of those world-bit pairs crossed with each kept action bit —
//!    and counts their outcomes in a bounded cache.
//!
//! # Admission
//!
//! When a candidate reaches `MindConfig::min_support` observations it is
//! judged by an integer log-likelihood ratio against the facet's base rates
//! (the fixed-point [`crate::log2`] primitive is the only nonlinearity):
//!
//! ```text
//! llr = Σ_outcome count × log2(P(count | candidate) / P(count | facet))
//! ```
//!
//! A candidate is admitted when its absolute evidence passes
//! `MindConfig::mi_abs` (bits of evidence), *and* its density — evidence
//! per observation — passes `MindConfig::mi_density`. A candidate that
//! reaches twice the support without ever qualifying is dropped and its
//! cache slot freed: honest failure, no zombie counting.
//!
//! When the concept table is full, the weakest concept (smallest `|weight|`,
//! ties: oldest) is replaced only if the newcomer is stronger. The table is
//! the mind's *working vocabulary*, and it stays strong, not big.

use alloc::vec::Vec;

use crate::bits::{Obs, ACTION_BASE};
use crate::facet::{Candidate, Concept, Facet};
use crate::log2::log2_fp;

/// What the mind decided on, for the learn step that follows the outcome.
#[derive(Clone, Debug)]
pub struct SeenStep {
    /// The decide-time world observation (action region clear).
    pub world_obs: Obs,
    /// The stable tag of the chosen action.
    pub tag: u32,
    /// The legal action count at decide time.
    pub count: u16,
    /// Ids of concepts active on the chosen observation.
    pub active: Vec<usize>,
}

/// One recorded decision of an episode: everything terminal credit needs.
///
/// The observation is the decide-time world bits (action region clear); the
/// tag and count rebuild the decided observation during the replay.
#[derive(Clone, Default, Debug)]
pub struct EligibleMove {
    /// The decide-time world observation.
    pub world_obs: Obs,
    /// The stable tag of the chosen action.
    pub tag: u32,
    /// The legal action count at decide time.
    pub count: u16,
    /// The step's index within the episode, for recency weighting.
    pub t: u32,
}

/// The episode's eligibility trace: per side, what each recorded decision
/// touched, in order, bounded by the mind's cap.
///
/// Sparse worlds (terminal reward only) credit whole episodes through this
/// trace: the bits and concepts of every step are bumped by the terminal
/// sign, and every recorded decision's candidate conjunctions are replayed
/// and counted with it, so sparse worlds admit concepts exactly like dense
/// ones do. When a list is full, further steps are not recorded: the
/// earliest decisions of a very long episode keep the credit.
#[derive(Clone, Debug)]
pub struct Eligibility {
    /// Set bits per recorded step, per side.
    pub bits: [Vec<usize>; 2],
    /// Active concept ids per recorded step, per side.
    pub concepts: [Vec<usize>; 2],
    /// Recorded decisions per side, for the candidate replay.
    pub moves: [Vec<EligibleMove>; 2],
    /// Maximum recorded steps per list.
    pub cap: usize,
}

impl Eligibility {
    /// An empty trace with a per-list cap.
    pub fn new(cap: usize) -> Eligibility {
        Eligibility {
            bits: [Vec::new(), Vec::new()],
            concepts: [Vec::new(), Vec::new()],
            moves: [Vec::new(), Vec::new()],
            cap,
        }
    }

    /// Record one step for `side`: the bits it set, the concepts it used
    /// and the decision it made.
    pub fn record(&mut self, side: u8, bits: &[usize], concepts: &[usize], mv: EligibleMove) {
        let s = (side & 1) as usize;
        // A full trace keeps the recent decisions. The moves that decide an
        // episode are the late ones; dropping them and keeping the opening
        // wander is how a long episode stops teaching.
        push_recent(&mut self.bits[s], bits, self.cap);
        push_recent(&mut self.concepts[s], concepts, self.cap);
        if self.moves[s].len() >= self.cap && self.cap > 0 {
            self.moves[s].remove(0);
        }
        if self.moves[s].len() < self.cap {
            self.moves[s].push(mv);
        }
    }
}

/// One learn step over an immediate outcome.
///
/// A zero reward still advances the facet (the step was lived) but counts
/// nothing: no bit, no concept, no candidate. The facets of sparse worlds
/// grow entirely through [`apply_terminal`] instead. The facet's cached
/// weights are refreshed for every touched bit before returning.
pub fn learn_step(facet: &mut Facet, seen: &SeenStep, reward: i16, cfg: &MindConfigRef) {
    facet.steps = facet.steps.saturating_add(1);
    if reward == 0 {
        return;
    }
    let positive = reward > 0;
    let negative = reward < 0;
    if positive {
        facet.pos_total = facet.pos_total.saturating_add(64);
    }
    if negative {
        facet.neg_total = facet.neg_total.saturating_add(64);
    }

    // The full decided observation: world bits plus the chosen action bits.
    let mut obs = seen.world_obs;
    obs.clear_action();
    obs.write_action(seen.tag, seen.count);
    let mut set_bits = Vec::new();
    obs.set_bits(&mut set_bits);

    // Tier-1 counting and the touched-bit refresh list. An immediate
    // outcome is its own full-weight step.
    for &b in set_bits.iter() {
        if positive {
            Facet::add(&mut facet.bit_pos[b], 64);
        } else if negative {
            Facet::add(&mut facet.bit_neg[b], 64);
        }
    }

    // Concept evidence.
    for &id in seen.active.iter() {
        if let Some(c) = facet.concepts.get_mut(id) {
            c.seen = c.seen.saturating_add(1);
            if positive {
                Facet::add(&mut c.pos, 64);
            } else if negative {
                Facet::add(&mut c.neg, 64);
            }
        }
    }

    // Candidate counting and admission.
    let touched = count_candidates(facet, &set_bits, positive, 64);
    for slot in touched {
        admit_pass(facet, slot, cfg);
    }

    for &b in set_bits.iter() {
        facet.refresh_bit(b);
    }
}

/// Apply a terminal outcome to one side's eligibility trace.
///
/// `credit` is the reward *from that side's point of view* (the session
/// negates it for the opponent in zero-sum worlds). Three things happen:
///
/// 1. every recorded occurrence of a bit or concept is bumped by the
///    credit's sign (the trace's bit and concept lists);
/// 2. every recorded decision is replayed through the candidate cache and
///    counted with the credit's sign — this is what lets sparse worlds
///    grow concepts at all;
/// 3. the totals move once and the touched bit weights are refreshed.
///
/// Dense episodes (some step already paid a nonzero immediate reward)
/// never reach this function: their evidence came in per step.
pub fn apply_terminal(
    facet: &mut Facet,
    elig: &Eligibility,
    side: u8,
    credit: i16,
    cfg: &MindConfigRef,
    episode_len: u32,
) {
    let s = (side & 1) as usize;
    if credit == 0 {
        return;
    }
    let positive = credit > 0;
    if positive {
        facet.pos_total = facet.pos_total.saturating_add(64);
    } else {
        facet.neg_total = facet.neg_total.saturating_add(64);
    }
    let mut touched = Vec::new();
    let mut seen_bits = [false; crate::bits::OBS_BITS];
    for &b in elig.bits[s].iter() {
        if b < crate::bits::OBS_BITS && !seen_bits[b] {
            seen_bits[b] = true;
            touched.push(b);
        }
        if positive {
            Facet::add(&mut facet.bit_pos[b], 64);
        } else {
            Facet::add(&mut facet.bit_neg[b], 64);
        }
    }
    for &id in elig.concepts[s].iter() {
        if let Some(c) = facet.concepts.get_mut(id) {
            c.seen = c.seen.saturating_add(1);
            if positive {
                Facet::add(&mut c.pos, 64);
            } else {
                Facet::add(&mut c.neg, 64);
            }
        }
    }
    for b in touched {
        facet.refresh_bit(b);
    }
    // Replay the recorded decisions: the episode's candidate conjunctions
    // are counted with the terminal sign, recency-weighted, and judged
    // for admission.
    let mut slots = Vec::new();
    for mv in elig.moves[s].iter() {
        let age = episode_len.saturating_sub(mv.t + 1);
        let weight = step_weight(age);
        let mut obs = mv.world_obs;
        obs.clear_action();
        obs.write_action(mv.tag, mv.count);
        let mut set_bits = Vec::new();
        obs.set_bits(&mut set_bits);
        for slot in count_candidates(facet, &set_bits, positive, weight) {
            if !slots.contains(&slot) {
                slots.push(slot);
            }
        }
    }
    for slot in slots {
        admit_pass(facet, slot, cfg);
    }
}

/// The subset of [`crate::mind::MindConfig`] the growth engine needs. The full config
/// lives in [`crate::mind::MindConfig`]; this view keeps `learn` decoupled
/// from the container.
#[derive(Clone, Copy, Debug)]
pub struct MindConfigRef {
    /// Concept table budget.
    pub concept_budget: usize,
    /// Minimum candidate support before admission is judged.
    pub min_support: u32,
    /// Absolute evidence threshold, in 1/64 bits.
    pub mi_abs: i64,
    /// Evidence-per-observation threshold, in 1/64 bits.
    pub mi_density: i64,
    /// Admit conjunctions whose evidence is reliably negative.
    pub admit_negative: bool,
}

impl MindConfigRef {
    /// The shipped defaults.
    pub const DEFAULT: MindConfigRef = MindConfigRef {
        concept_budget: 512,
        min_support: 24,
        mi_abs: 128,
        mi_density: 20,
        admit_negative: false,
    };
}

/// Propose and count candidates for one step.
///
/// Candidates are the conjunctions of the up-to-three most salient world
/// bits (by `|weight|`, ties: lower index) with the up-to-eight lowest
/// action bits set in the chosen tag/count region, plus the three pairs of
/// the salient bits themselves, plus each of those pairs crossed with each
/// kept action bit. Every candidate is counted in the cache at its hashed
/// slot: same key accumulates, a different key restarts the slot, an empty
/// slot is installed fresh.
///
/// Returns the touched slots, in counting order.
/// The evidence weight of a step: `64` for a full-weight step (an
/// immediate outcome, or the final step of a terminal credit), halving per
/// step of age, floored at `1`.
///
/// Recency weighting is what keeps terminal credit honest: the moves that
/// actually decided the episode carry dozens of times the evidence of the
/// early wandering, so conjunctions like "goal-is-North and take-North"
/// separate from noise instead of averaging into it.
fn step_weight(age: u32) -> u32 {
    if age >= 6 {
        1
    } else {
        64 >> age
    }
}

fn count_candidates(
    facet: &mut Facet,
    set_bits: &[usize],
    positive: bool,
    weight: u32,
) -> Vec<usize> {
    // Salient world bits.
    let mut salient = Vec::new();
    for &b in set_bits.iter() {
        if b < ACTION_BASE {
            salient.push((facet.bit_w[b].unsigned_abs(), b));
        }
    }
    salient.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    salient.truncate(3);

    // Lowest set tag bits of the chosen action (bits 448..479). The
    // legal-count bits stay out: they are state context, not action
    // identity, and in worlds with a constant legal count they would ride
    // along in every conjunction as pure redundancy.
    let mut action_bits = Vec::new();
    for &b in set_bits.iter() {
        if (ACTION_BASE..ACTION_BASE + 32).contains(&b) {
            action_bits.push(b);
        }
    }
    action_bits.sort_unstable();
    action_bits.truncate(8);

    // Pair up.
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    for &w in salient.iter() {
        for &a in action_bits.iter() {
            pairs.push((w.1, a));
        }
    }
    for i in 0..salient.len() {
        for j in (i + 1)..salient.len() {
            pairs.push((salient[i].1, salient[j].1));
        }
    }

    // Order-2 triples: each pair of salient world bits crossed with each
    // kept action-tag bit. Pair admission stays as it is.
    let mut triples: Vec<(usize, usize, usize)> = Vec::new();
    for i in 0..salient.len() {
        for j in (i + 1)..salient.len() {
            for &a in action_bits.iter() {
                triples.push((salient[i].1, salient[j].1, a));
            }
        }
    }

    let mut touched = Vec::with_capacity(pairs.len() + triples.len());
    for (x, y) in pairs {
        if x == y {
            continue;
        }
        let mut mask = Obs::ZERO;
        mask.set(x);
        mask.set(y);
        let mut pattern = Obs::ZERO;
        pattern.set(x);
        pattern.set(y);
        let slot = place_candidate(facet, &mask, &pattern);
        let cand = &mut facet.cands[slot];
        if cand.is_empty() || cand.mask != mask || cand.pattern != pattern {
            *cand = Candidate {
                mask,
                pattern,
                seen: 1,
                pos: if positive { weight } else { 0 },
                neg: if positive { 0 } else { weight },
            };
        } else {
            Facet::bump(&mut cand.seen);
            if positive {
                Facet::add(&mut cand.pos, weight);
            } else {
                Facet::add(&mut cand.neg, weight);
            }
        }
        touched.push(slot);
    }
    for (x, y, z) in triples {
        if x == y || x == z || y == z {
            continue;
        }
        let mut mask = Obs::ZERO;
        mask.set(x);
        mask.set(y);
        mask.set(z);
        let mut pattern = Obs::ZERO;
        pattern.set(x);
        pattern.set(y);
        pattern.set(z);
        let slot = place_candidate(facet, &mask, &pattern);
        let cand = &mut facet.cands[slot];
        if cand.is_empty() || cand.mask != mask || cand.pattern != pattern {
            *cand = Candidate {
                mask,
                pattern,
                seen: 1,
                pos: if positive { weight } else { 0 },
                neg: if positive { 0 } else { weight },
            };
        } else {
            Facet::bump(&mut cand.seen);
            if positive {
                Facet::add(&mut cand.pos, weight);
            } else {
                Facet::add(&mut cand.neg, weight);
            }
        }
        touched.push(slot);
    }
    touched
}

/// Keep the newest `cap` entries of a flat eligibility list.
fn push_recent(list: &mut Vec<usize>, extra: &[usize], cap: usize) {
    if cap == 0 {
        return;
    }
    list.extend_from_slice(extra);
    if list.len() > cap {
        let drop = list.len() - cap;
        list.drain(0..drop);
    }
}

/// Find a cache slot for this conjunction.
///
/// The home slot is the hash. A collision used to restart the occupant and
/// throw its evidence away. Probe a short window, and only then replace the
/// weakest candidate in that window.
fn place_candidate(facet: &Facet, mask: &Obs, pattern: &Obs) -> usize {
    let start = slot_of(mask, pattern, facet.cands.len());
    let mut weakest = start;
    let mut weakest_seen = u32::MAX;
    for k in 0..8 {
        let slot = (start + k) % facet.cands.len();
        let cand = &facet.cands[slot];
        if cand.is_empty() || (cand.mask == *mask && cand.pattern == *pattern) {
            return slot;
        }
        if cand.seen < weakest_seen {
            weakest = slot;
            weakest_seen = cand.seen;
        }
    }
    weakest
}

/// Slot index of a (mask, pattern) conjunction: a fixed SplitMix-style mix
/// of the words, folded into the cache.
fn slot_of(mask: &Obs, pattern: &Obs, slots: usize) -> usize {
    let mut z = 0x243F_6A88_85A3_08D3u64;
    for i in 0..crate::bits::OBS_WORDS {
        z ^= mask
            .word(i)
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .rotate_left(17);
        z ^= pattern
            .word(i)
            .wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
            .rotate_left(31);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    }
    (z % slots as u64) as usize
}

/// Judge one touched slot: admit, free, or keep counting.
fn admit_pass(facet: &mut Facet, slot: usize, cfg: &MindConfigRef) {
    let cand = &facet.cands[slot];
    if cand.is_empty() {
        return;
    }
    if cand.seen < cfg.min_support {
        return;
    }
    let llr = candidate_llr(facet, cand);
    let s = (cand.pos + cand.neg + 2) as i64;
    let density = if s > 0 { (llr * 64) / s } else { 0 };
    // Admit a conjunction that reliably predicts success or failure.
    // A mind that can only crystallize "this worked" cannot learn what to avoid.
    let strong_positive = llr >= cfg.mi_abs && density >= cfg.mi_density;
    let strong_negative = cfg.admit_negative && llr <= -cfg.mi_abs && density <= -cfg.mi_density;
    if strong_positive || strong_negative {
        admit_candidate(facet, slot);
    } else if cand.seen >= cfg.min_support * 2 {
        // Judged twice without qualifying: free the slot.
        facet.cands[slot] = Candidate::empty();
    }
}

/// Fixed-point log-likelihood ratio of a candidate against the facet's base
/// rates, in 1/64 bits.
///
/// `llr = Σ_i count_i × log2(P(count_i | candidate) / P(count_i | facet))`
/// with the `+1` smoothed candidate counts and the facet's `+1` smoothed
/// outcome totals. Positive means the candidate tilts positive.
pub fn candidate_llr(facet: &Facet, cand: &Candidate) -> i64 {
    let p = u64::from(cand.pos + 1);
    let n = u64::from(cand.neg + 1);
    let s = p + n;
    let gp = u64::from(facet.base_positive());
    let gn = u64::from(facet.base_negative());
    let g = gp + gn;
    let tp = i64::from(log2_fp(p.saturating_mul(g)) - log2_fp(s.saturating_mul(gp)));
    let tn = i64::from(log2_fp(n.saturating_mul(g)) - log2_fp(s.saturating_mul(gn)));
    (p as i64) * tp + (n as i64) * tn
}

/// Admit the candidate in `slot` as a concept.
///
/// A full table evicts its weakest concept only when the newcomer is
/// stronger; otherwise the newcomer is dropped. Either way the candidate
/// slot is freed — admitted or rejected, this conjunction has been judged.
fn admit_candidate(facet: &mut Facet, slot: usize) {
    let cand = facet.cands[slot];
    // The same conjunction must not occupy two rows. A second copy would
    // spend the budget and count the same evidence again in every score.
    if facet
        .concepts
        .iter()
        .any(|c| c.mask == cand.mask && c.pattern == cand.pattern)
    {
        facet.cands[slot] = Candidate::empty();
        return;
    }
    let born = facet.steps;
    let concept = Concept {
        mask: cand.mask,
        pattern: cand.pattern,
        pos: cand.pos,
        neg: cand.neg,
        born,
        seen: 0,
    };
    if facet.concepts.len() < facet.concept_budget {
        facet.concepts.push(concept);
    } else {
        // Weakest: smallest |weight|, ties: smallest born (oldest).
        let mut weakest = 0usize;
        let mut weakest_w = i32::MAX;
        for (i, c) in facet.concepts.iter().enumerate() {
            let w = c.weight().abs();
            if w < weakest_w || (w == weakest_w && c.born < facet.concepts[weakest].born) {
                weakest = i;
                weakest_w = w;
            }
        }
        let newcomer_w = concept.weight().abs();
        if newcomer_w > weakest_w {
            facet.concepts[weakest] = concept;
        }
    }
    facet.cands[slot] = Candidate::empty();
}

#[cfg(test)]
mod tests {
    use super::{
        admit_candidate, admit_pass, apply_terminal, candidate_llr, count_candidates, learn_step,
        slot_of, Eligibility, EligibleMove, MindConfigRef, SeenStep,
    };
    use crate::bits::Obs;
    use crate::facet::{Candidate, Concept, Facet};
    use crate::world::world_id;
    use alloc::vec::Vec;

    fn facet() -> Facet {
        Facet::new(world_id("grid", 1, &[]), "grid", 512)
    }

    fn seen(obs_bits: &[usize], tag: u32, count: u16) -> SeenStep {
        let mut world_obs = Obs::ZERO;
        for &b in obs_bits {
            world_obs.set(b);
        }
        SeenStep {
            world_obs,
            tag,
            count,
            active: Vec::new(),
        }
    }

    fn cfg() -> MindConfigRef {
        MindConfigRef::DEFAULT
    }

    #[test]
    fn zero_rewards_change_no_counters() {
        let mut f = facet();
        let s = seen(&[4, 9], 3, 4);
        learn_step(&mut f, &s, 0, &cfg());
        assert_eq!(f.pos_total, 0);
        assert_eq!(f.neg_total, 0);
        assert_eq!(f.bit_pos[4], 0);
    }

    #[test]
    fn rewards_count_into_bits_and_totals() {
        let mut f = facet();
        // Chosen action tag 1 sets action bit 448. A full-weight step
        // counts 64 units of evidence.
        let s = seen(&[4, 9], 1, 4);
        learn_step(&mut f, &s, 7, &cfg());
        assert_eq!(f.pos_total, 64);
        assert_eq!(f.bit_pos[4], 64);
        assert_eq!(f.bit_pos[9], 64);
        assert_eq!(f.bit_pos[448], 64);
        assert!(f.bit_w[4] > 0);
        learn_step(&mut f, &s, -7, &cfg());
        assert_eq!(f.neg_total, 64);
        assert_eq!(f.bit_neg[4], 64);
    }

    #[test]
    fn candidates_gain_support_then_admit() {
        let mut f = facet();
        let mut slots = Vec::new();
        for _ in 0..MindConfigRef::DEFAULT.min_support {
            let touched = count_candidates(&mut f, &[4, 9, 448], true, 64);
            slots = touched;
        }
        // (b4,b9), (b4,a0), (b9,a0), and the triple (b4,b9,a0).
        assert_eq!(slots.len(), 4);
        // Force admission by a strong outcome imbalance.
        let mut f2 = facet();
        for _ in 0..MindConfigRef::DEFAULT.min_support {
            count_candidates(&mut f2, &[4, 9, 448], true, 64);
        }
        for slot in slots.iter().copied() {
            admit_pass(&mut f2, slot, &cfg());
        }
        // 24 positive observations, none negative, against a 0/0 base:
        // decisive.
        assert_eq!(f2.concepts.len(), 4);
        assert!(f2.concepts.iter().all(|c| c.pos == 24 * 64));
        assert!(f2.concepts.iter().any(|c| {
            let mut bits = Vec::new();
            c.bits(&mut bits);
            bits == [4, 9, 448]
        }));
    }

    #[test]
    fn the_same_conjunction_is_admitted_once() {
        let mut f = facet();
        let mut slots = Vec::new();
        for _ in 0..MindConfigRef::DEFAULT.min_support {
            slots = count_candidates(&mut f, &[4, 9, 448], true, 64);
        }
        for slot in slots.iter().copied() {
            admit_pass(&mut f, slot, &cfg());
        }
        assert_eq!(f.concepts.len(), 4);
        for _ in 0..MindConfigRef::DEFAULT.min_support {
            slots = count_candidates(&mut f, &[4, 9, 448], true, 64);
        }
        for slot in slots.iter().copied() {
            admit_candidate(&mut f, slot);
        }
        assert_eq!(f.concepts.len(), 4);
    }

    #[test]
    fn balanced_candidates_never_admit() {
        let mut f = facet();
        let mut slots = Vec::new();
        for i in 0..(MindConfigRef::DEFAULT.min_support * 2) {
            let touched = count_candidates(&mut f, &[4, 9, 448], i % 2 == 0, 64);
            slots = touched;
        }
        for slot in slots.iter().copied() {
            admit_pass(&mut f, slot, &cfg());
        }
        assert_eq!(f.concepts.len(), 0);
        // And the slots were freed after the failed judgement.
        assert!(f.cands.iter().all(|c| c.is_empty()));
    }

    #[test]
    fn llr_reads_the_evidence_direction() {
        let mut f = facet();
        f.pos_total = 100;
        f.neg_total = 100;
        let strong = Candidate {
            mask: Obs::ZERO,
            pattern: Obs::ZERO,
            seen: 24,
            pos: 20,
            neg: 4,
        };
        let llr = candidate_llr(&f, &strong);
        assert!(llr > super::MindConfigRef::DEFAULT.mi_abs, "llr {llr}");
        let weak = Candidate {
            seen: 24,
            pos: 12,
            neg: 12,
            ..strong
        };
        assert!(candidate_llr(&f, &weak) < 64);
    }

    #[test]
    fn terminal_credit_applies_to_the_trace() {
        let mut f = facet();
        let mut elig = Eligibility::new(64);
        elig.record(
            0,
            &[4, 9],
            &[],
            EligibleMove {
                world_obs: Obs::ZERO,
                tag: 1,
                count: 2,
                t: 0,
            },
        );
        let before = f.bit_pos[4];
        apply_terminal(&mut f, &elig, 0, 48, &cfg(), 1);
        assert_eq!(f.bit_pos[4], before + 64);
        assert_eq!(f.pos_total, 64);
        apply_terminal(&mut f, &elig, 0, 0, &cfg(), 1);
        assert_eq!(f.pos_total, 64);
    }

    #[test]
    fn terminal_credit_replays_candidates_with_the_sign() {
        let mut f = facet();
        // A mixed base rate, so an always-positive candidate is informative
        // (with a constant base, information is genuinely zero).
        f.pos_total = 50;
        f.neg_total = 50;
        let mut elig = Eligibility::new(64);
        let mut world_obs = Obs::ZERO;
        world_obs.set(4);
        elig.record(
            0,
            &[4],
            &[],
            EligibleMove {
                world_obs,
                tag: 1,
                count: 2,
                t: 0,
            },
        );
        for _ in 0..MindConfigRef::DEFAULT.min_support {
            apply_terminal(&mut f, &elig, 0, 48, &cfg(), 1);
        }
        // The (b4, a0) conjunction must have been replayed into concepts.
        assert!(!f.concepts.is_empty(), "concepts: {:?}", f.concepts.len());
        assert!(f.concepts[0].pos == MindConfigRef::DEFAULT.min_support * 64);
    }

    #[test]
    fn eligibility_caps_its_lists() {
        let mut e = Eligibility::new(4);
        for _ in 0..8 {
            e.record(0, &[4], &[], EligibleMove::default());
        }
        assert_eq!(e.bits[0].len(), 4);
        assert_eq!(e.bits[1].len(), 0);
        assert_eq!(e.moves[0].len(), 4);
    }

    #[test]
    fn a_full_trace_keeps_the_recent_moves() {
        let mut e = Eligibility::new(2);
        for t in 0..4u32 {
            e.record(
                0,
                &[t as usize],
                &[],
                EligibleMove {
                    t,
                    ..EligibleMove::default()
                },
            );
        }
        assert_eq!(
            e.moves[0]
                .iter()
                .map(|m| m.t)
                .collect::<Vec<_>>()
                .as_slice(),
            &[2, 3]
        );
        assert_eq!(e.bits[0].as_slice(), &[2, 3]);
    }

    #[test]
    fn slot_hashes_are_stable_and_bounded() {
        let mut mask = Obs::ZERO;
        mask.set(4);
        mask.set(448);
        let mut pattern = Obs::ZERO;
        pattern.set(4);
        pattern.set(448);
        let a = slot_of(&mask, &pattern, 512);
        let b = slot_of(&mask, &pattern, 512);
        assert_eq!(a, b);
        assert!(a < 512);
        assert!(slot_of(&mask, &pattern, 3) < 3);
        let mut other = mask;
        other.set(9);
        assert_ne!(slot_of(&other, &pattern, 512), a);
    }

    #[test]
    fn weakest_concepts_are_evicted_first() {
        let mut f = facet();
        f.concept_budget = 1;
        let mut mask = Obs::ZERO;
        mask.set(4);
        let mut pattern = Obs::ZERO;
        pattern.set(4);
        f.concepts.push(Concept {
            mask,
            pattern,
            pos: 2,
            neg: 2,
            born: 0,
            seen: 0,
        });
        let mut next_mask = Obs::ZERO;
        next_mask.set(9);
        let mut next_pattern = Obs::ZERO;
        next_pattern.set(9);
        f.cands[0] = Candidate {
            mask: next_mask,
            pattern: next_pattern,
            seen: 24,
            pos: 20,
            neg: 4,
        };
        admit_candidate(&mut f, 0);
        assert_eq!(f.concepts.len(), 1);
        assert_eq!(f.concepts[0].pos, 20);
        assert!(f.cands[0].is_empty());
    }
}
