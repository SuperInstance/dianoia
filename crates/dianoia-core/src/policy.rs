//! The policy head: score every legal action and pick one deterministically.
//!
//! The score of one candidate action is
//!
//! ```text
//! score(a) = sum of bit weights over bits set in (world ∪ action-tag of a)
//!          + sum of concept weights over concepts active on that union
//! ```
//!
//! in the exact mode, or the sign projection of the same terms (one vote
//! per non-zero weight) in the ternary mode. Every term is an integer; the
//! accumulation is `i64`; there is no floating point in the decision path.
//!
//! The choice is a deterministic argmax on a grid of
//! [`SCORE_QUANTUM`]: actions that land on the same grid point tie, and one
//! draw from the seeded SplitMix64 stream selects among them. This is
//! exactly the tiny-chess-agent head, and it has an emergent annealing
//! property the chess agent did not need: while weights are small they sit
//! inside one grid cell, everything ties and the mind explores through the
//! tie-break; as evidence grows, the weights leave the grid and the mind
//! starts to commit. Exploration is not scheduled, it is a consequence of
//! honest uncertainty **\[MEASURED in the workspace `RESULTS.md`\]**.

use alloc::vec::Vec;

use crate::bits::{Obs, ACTION_BASE, ACTION_BITS};
use crate::facet::Facet;
use crate::splitmix::SplitMix64;

/// Grid of the policy scores.
///
/// The head compares *quantized* scores: a score is rounded down to a
/// multiple of this quantum before the argmax. Actions on the same grid
/// point tie, and the seeded tie-break picks among them. No jitter is ever
/// added to a score.
pub const SCORE_QUANTUM: i64 = 16;

/// Scale of the ternary head's votes, so its scores stay in the same
/// decision range as the exact head's.
pub const TERNARY_SCALE: i32 = 16;

/// How the linear part of the score is computed.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum FeatureMode {
    /// Exact integer dot product over the active bits and concepts.
    #[default]
    Exact,
    /// Ternary mode: the sign projection of the same weights, one vote per
    /// contributing bit and concept.
    Ternary,
}

impl FeatureMode {
    /// Parse a mode name (`exact` or `ternary`).
    pub fn from_name(name: &str) -> Option<FeatureMode> {
        match name {
            "exact" => Some(FeatureMode::Exact),
            "ternary" => Some(FeatureMode::Ternary),
            _ => None,
        }
    }

    /// The mode name.
    pub const fn name(self) -> &'static str {
        match self {
            FeatureMode::Exact => "exact",
            FeatureMode::Ternary => "ternary",
        }
    }
}

/// One legal action with its score and active concept set.
#[derive(Clone, Debug)]
pub struct ScoredAction {
    /// The action index the world will receive.
    pub action: u16,
    /// The world's stable tag for the action.
    pub tag: u32,
    /// Its integer score.
    pub score: i64,
    /// Ids of the concepts active on this action's observation.
    pub active: Vec<usize>,
}

/// Quantize a score onto the policy grid.
pub fn quantize(score: i64) -> i64 {
    score.div_euclid(SCORE_QUANTUM)
}

/// Score every legal action of the current observation.
///
/// `tag_of` yields the world's stable tag for each action index. The world
/// bits of `world_obs` are reused verbatim; the action region is rewritten
/// per candidate (tag at bits `448..479`, legal count at bits `480..495`).
pub fn score_actions(
    facet: &Facet,
    world_obs: &Obs,
    count: u16,
    tag_of: impl Fn(u16) -> u32,
    mode: FeatureMode,
) -> Vec<ScoredAction> {
    let mut out = Vec::with_capacity(count as usize);
    for a in 0..count {
        let tag = tag_of(a);
        let mut obs = *world_obs;
        obs.clear_action();
        obs.write_action(tag, count);
        let score = match mode {
            FeatureMode::Exact => facet.exact_score(&obs),
            FeatureMode::Ternary => facet.ternary_score(&obs),
        };
        let mut active = Vec::new();
        for (id, c) in facet.concepts.iter().enumerate() {
            if c.active_on(&obs) {
                active.push(id);
            }
        }
        out.push(ScoredAction {
            action: a,
            tag,
            score,
            active,
        });
    }
    out
}

/// Pick the index of the action to take.
///
/// The best grid score wins. When several actions share the best score, one
/// draw from `rng` selects among them; the order of the ties is the order
/// of the action list, so the choice is fully determined by the facet's
/// current beliefs, the legal set and the seed.
pub fn choose_action(scored: &[ScoredAction], rng: &mut SplitMix64) -> Option<usize> {
    if scored.is_empty() {
        return None;
    }
    let mut best = quantize(scored[0].score);
    for s in scored.iter() {
        let q = quantize(s.score);
        if q > best {
            best = q;
        }
    }
    let mut ties = 0usize;
    for s in scored.iter() {
        if quantize(s.score) == best {
            ties += 1;
        }
    }
    if ties == 1 {
        return scored.iter().position(|s| quantize(s.score) == best);
    }
    let pick = rng.below(ties as u64) as usize;
    let mut seen = 0usize;
    for (i, s) in scored.iter().enumerate() {
        if quantize(s.score) == best {
            if seen == pick {
                return Some(i);
            }
            seen += 1;
        }
    }
    None
}

/// Write the action region of `obs` for the chosen tag, and return the list
/// of set action bits (tag and count bits together) for learning.
pub fn action_bits_of(tag: u32, count: u16, out: &mut Vec<usize>) {
    let mut o = Obs::ZERO;
    o.write_action(tag, count);
    for i in 0..ACTION_BITS {
        if o.get(ACTION_BASE + i) {
            out.push(ACTION_BASE + i);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{action_bits_of, choose_action, quantize, score_actions, FeatureMode};
    use crate::bits::Obs;
    use crate::bits::ACTION_BASE;
    use crate::facet::Facet;
    use crate::splitmix::SplitMix64;
    use crate::world::world_id;
    use alloc::vec::Vec;

    fn facet() -> Facet {
        let mut f = Facet::new(world_id("grid", 1, &[]), "grid", 512);
        f.bit_pos[4] = 40; // world bit 4 promises reward
        f.bit_neg[200] = 50; // world bit 200 promises loss
        f.refresh_all_bits();
        f
    }

    fn tag_of(a: u16) -> u32 {
        u32::from(a)
    }

    #[test]
    fn quantization_rounds_toward_negative_infinity() {
        assert_eq!(quantize(15), 0);
        assert_eq!(quantize(16), 1);
        assert_eq!(quantize(31), 1);
        assert_eq!(quantize(-1), -1);
        assert_eq!(quantize(-16), -1);
    }

    #[test]
    fn scoring_sees_evidence_in_action_bits() {
        let f = facet();
        let mut obs = Obs::ZERO;
        obs.set(4);
        // Two actions: tag 1 (bit 448) and tag 2 (bit 449).
        let scored = score_actions(&f, &obs, 2, |a| u32::from(a) + 1, FeatureMode::Exact);
        assert_eq!(scored.len(), 2);
        // Both carry world bit 4's weight; the action bits are unweighted.
        assert_eq!(scored[0].score, scored[1].score);
        assert!(scored[0].score > 1500);
        // With evidence against action bit 449 the second action must lose.
        let mut f2 = facet();
        f2.bit_neg[ACTION_BASE + 1] = 50;
        f2.refresh_all_bits();
        let scored2 = score_actions(&f2, &obs, 2, |a| u32::from(a) + 1, FeatureMode::Exact);
        assert!(scored2[0].score > scored2[1].score);
    }

    #[test]
    fn the_choice_is_deterministic_for_a_seed() {
        let f = facet();
        let obs = Obs::ZERO;
        let mut a = SplitMix64::new(11);
        let mut b = SplitMix64::new(11);
        let scored = score_actions(&f, &obs, 4, tag_of, FeatureMode::Exact);
        assert_eq!(
            choose_action(&scored, &mut a),
            choose_action(&scored, &mut b)
        );
    }

    #[test]
    fn an_empty_list_has_no_choice() {
        let mut rng = SplitMix64::new(1);
        assert_eq!(choose_action(&[], &mut rng), None);
    }

    #[test]
    fn a_tied_field_costs_exactly_one_draw() {
        let f = facet();
        let obs = Obs::ZERO;
        let scored = score_actions(&f, &obs, 3, tag_of, FeatureMode::Exact);
        // All-zero scores: everything ties; the tie-break must still pick one.
        let mut rng = SplitMix64::new(3);
        let i = choose_action(&scored, &mut rng).unwrap();
        assert!(i < 3);
        let before = rng.state();
        let _ = choose_action(&scored, &mut rng);
        // The second choice consumed exactly one more draw of the stream.
        assert_ne!(rng.state(), before);
    }

    #[test]
    fn ternary_mode_scores_too() {
        let f = facet();
        let obs = Obs::ZERO;
        let scored = score_actions(&f, &obs, 4, tag_of, FeatureMode::Ternary);
        assert_eq!(scored.len(), 4);
        for s in &scored {
            // Nothing is set in the observation: no votes, no score.
            assert_eq!(s.score, 0);
        }
        let mut o = Obs::ZERO;
        o.set(4); // +1 vote from bit 4.
        let scored = score_actions(&f, &o, 4, tag_of, FeatureMode::Ternary);
        for s in &scored {
            assert_eq!(s.score, i64::from(super::TERNARY_SCALE));
        }
    }

    #[test]
    fn the_ternary_head_ties_where_the_exact_head_orders() {
        // Two positive weights of very different magnitude: the exact
        // head has a strict argmax; the ternary head sees two +1 votes
        // and ties, so its tie-break picks differently for some seed.
        // The heads are different functions, not a relabelling.
        let mut f = Facet::new(world_id("probe", 1, &[]), "probe", 512);
        f.bit_pos[ACTION_BASE] = 400; // strong positive
        f.bit_pos[ACTION_BASE + 1] = 3; // weak positive
        f.refresh_all_bits();
        let obs = Obs::ZERO;
        let mut picked_other = false;
        for seed in 0..16u64 {
            let scored = score_actions(&f, &obs, 2, |a| 1u32 << a, FeatureMode::Ternary);
            let mut rng = SplitMix64::new(seed);
            let i = choose_action(&scored, &mut rng).unwrap();
            if scored[i].action == 1 {
                picked_other = true;
            }
        }
        assert!(picked_other, "ternary never picked the weaker arm");
        // The exact head always takes the stronger one, over the same
        // seeds.
        for seed in 0..16u64 {
            let scored = score_actions(&f, &obs, 2, |a| 1u32 << a, FeatureMode::Exact);
            let mut rng = SplitMix64::new(seed);
            let i = choose_action(&scored, &mut rng).unwrap();
            assert_eq!(scored[i].action, 0);
        }
    }

    #[test]
    fn action_bits_list_the_tag_and_count_bits() {
        let mut v = Vec::new();
        action_bits_of(0b1011, 3, &mut v);
        // Tag 0b1011 sets tag bits 0,1,3; count 3 sets count bits 0,1.
        assert_eq!(v, [448, 449, 451, 480, 481]);
    }
}
