//! One decision at a time, for a mind that learns while a host is running.
//!
//! A [`crate::World`] is the right shape for a closed episode. A live host —
//! a request loop, a robot, a deployment — often has one observation, a set
//! of legal actions, and a reward that arrives afterwards. This module is
//! that shape. The scoring, the tie-break, and the counting are the same
//! ones the session runner uses.

use alloc::vec::Vec;

use crate::bits::Obs;
use crate::learn::{learn_step, MindConfigRef, SeenStep};
use crate::mind::Mind;
use crate::policy::{choose_action, score_actions, FeatureMode};
use crate::splitmix::SplitMix64;
use crate::world::world_id;
use plato_room_core::Digest;

/// Stable facet key for a named live world. The seed stays out of the id so
/// every request of one deployment counts into one understanding.
pub fn live_world_id(name: &str) -> Digest {
    world_id(name, 0, &[])
}

/// Choose one action for `obs` under the mind's current beliefs.
///
/// `tags` is the stable tag of each legal action. The choice is written back
/// as an index into that slice. Learning does not happen here: the reward is
/// not known yet.
pub fn decide(
    mind: &mut Mind,
    world: &str,
    obs: &Obs,
    tags: &[u32],
    step: u64,
) -> Option<(u16, i64)> {
    if tags.is_empty() || tags.len() > u16::MAX as usize {
        return None;
    }
    mind.config.admit_negative = true;
    let id = live_world_id(world);
    let facet_idx = ensure_facet(mind, id, world);
    let count = tags.len() as u16;
    let facet = &mind.facets[facet_idx];
    let scored = score_actions(facet, obs, count, |a| tags[a as usize], FeatureMode::Exact);
    let mut rng = SplitMix64::new(mind.seed ^ step.wrapping_mul(crate::splitmix::GOLDEN_GAMMA));
    let index = choose_action(&scored, &mut rng)?;
    Some((scored[index].action, scored[index].score))
}

/// Count one lived outcome into the mind.
///
/// `reward` uses the same sign convention as a world step: positive, negative,
/// or zero for "lived, but no credit".
pub fn learn(mind: &mut Mind, world: &str, obs: &Obs, tag: u32, action_count: u16, reward: i16) {
    mind.config.admit_negative = true;
    let id = live_world_id(world);
    let facet_idx = ensure_facet(mind, id, world);
    let mut world_obs = *obs;
    world_obs.clear_action();
    let mut chosen = world_obs;
    chosen.write_action(tag, action_count);
    let facet = &mind.facets[facet_idx];
    let mut active = Vec::new();
    for (i, concept) in facet.concepts.iter().enumerate() {
        if concept.active_on(&chosen) {
            active.push(i);
        }
    }
    let seen = SeenStep {
        world_obs,
        tag,
        count: action_count,
        active,
    };
    let cfg: MindConfigRef = mind.config.as_ref();
    learn_step(&mut mind.facets[facet_idx], &seen, reward, &cfg);
}

fn ensure_facet(mind: &mut Mind, id: Digest, name: &str) -> usize {
    if let Some(i) = mind.facets.iter().position(|f| f.world == id) {
        return i;
    }
    mind.facets.push(crate::facet::Facet::new(
        id,
        name,
        mind.config.concept_budget,
    ));
    mind.facets.len() - 1
}

#[cfg(test)]
mod tests {
    use super::{decide, learn, live_world_id};
    use crate::bits::Obs;
    use crate::mind::Mind;

    #[test]
    fn a_live_mind_prefers_the_action_that_paid() {
        let mut mind = Mind::blank(1);
        let mut obs = Obs::ZERO;
        obs.set(3);
        let tags = [1u32, 2u32];
        for step in 0..48u64 {
            let (action, _) = decide(&mut mind, "live-test", &obs, &tags, step).unwrap();
            let reward = if action == 0 { 1 } else { -1 };
            learn(
                &mut mind,
                "live-test",
                &obs,
                tags[action as usize],
                2,
                reward,
            );
        }
        let mut frozen = mind.clone();
        let mut wins = 0;
        for step in 100..120u64 {
            let (action, _) = decide(&mut frozen, "live-test", &obs, &tags, step).unwrap();
            if action == 0 {
                wins += 1;
            }
        }
        assert!(wins >= 16, "wins {wins}");
        assert!(mind.facet_of(&live_world_id("live-test")).is_some());
        assert_ne!(mind.identity_digest(), Mind::blank(1).identity_digest());
    }
}
