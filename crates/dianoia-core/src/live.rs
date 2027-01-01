//! One decision at a time, for a mind that learns while a host is running.
//!
//! A [`crate::World`] is the right shape for a closed episode. A live host —
//! a request loop, a robot, a deployment — often has one observation, a set
//! of legal actions, and a reward that arrives afterwards. This module is
//! that shape. The scoring, the tie-break, and the counting are the same
//! ones the session runner uses.
//!
//! A [`LiveTraces`] keeps the eligibility of decisions that have not yet
//! received a terminal reward. The trace is host state. It is not part of
//! the mind identity.

use alloc::string::String;
use alloc::vec::Vec;

use crate::bits::Obs;
use crate::learn::{
    apply_terminal, learn_step, Eligibility, EligibleMove, MindConfigRef, SeenStep,
};
use crate::mind::Mind;
use crate::policy::{choose_action, score_actions, FeatureMode};
use crate::splitmix::SplitMix64;
use crate::world::world_id;
use plato_room_core::{Canonical, DecodeError, Digest, Reader};

/// Magic of a persisted live eligibility sidecar.
pub const LIVE_TRACE_MAGIC: &[u8; 4] = b"DLIV";

/// Stable facet key for a named live world. The seed stays out of the id so
/// every request of one deployment counts into one understanding.
///
/// Closed worlds that the host already knows use that world's own id
/// instead, so a closed eval reads the facet the live loop trained.
pub fn live_world_id(name: &str) -> Digest {
    world_id(name, 0, &[])
}

/// Eligibility traces for a running live host, keyed by world name.
#[derive(Clone, Debug, Default)]
pub struct LiveTraces {
    worlds: Vec<(String, Eligibility)>,
}

impl LiveTraces {
    /// An empty set of traces.
    pub fn new() -> LiveTraces {
        LiveTraces { worlds: Vec::new() }
    }

    fn slot(&mut self, world: &str, cap: usize) -> &mut Eligibility {
        if let Some(i) = self.worlds.iter().position(|(name, _)| name == world) {
            return &mut self.worlds[i].1;
        }
        self.worlds
            .push((String::from(world), Eligibility::new(cap)));
        let last = self.worlds.len() - 1;
        &mut self.worlds[last].1
    }

    fn get(&self, world: &str) -> Option<&Eligibility> {
        self.worlds
            .iter()
            .find(|(name, _)| name == world)
            .map(|(_, elig)| elig)
    }

    /// Drop the trace for `world` after a terminal credit.
    pub fn clear(&mut self, world: &str) {
        if let Some(i) = self.worlds.iter().position(|(name, _)| name == world) {
            let cap = self.worlds[i].1.cap;
            self.worlds[i].1 = Eligibility::new(cap);
        }
    }

    /// Recorded decisions currently held for `world`.
    pub fn recorded(&self, world: &str) -> usize {
        self.get(world).map(|e| e.moves[0].len()).unwrap_or(0)
    }

    /// Encode the traces for a host sidecar. The mind identity ignores these
    /// bytes.
    pub fn encode(&self) -> Vec<u8> {
        let mut c = Canonical::new();
        c.bytes(LIVE_TRACE_MAGIC);
        c.u32(self.worlds.len() as u32);
        for (name, elig) in self.worlds.iter() {
            c.str(name);
            c.u32(elig.cap as u32);
            for side in 0..2 {
                c.u32(elig.bits[side].len() as u32);
                for &b in elig.bits[side].iter() {
                    c.u32(b as u32);
                }
                c.u32(elig.concepts[side].len() as u32);
                for &id in elig.concepts[side].iter() {
                    c.u32(id as u32);
                }
                c.u32(elig.moves[side].len() as u32);
                for mv in elig.moves[side].iter() {
                    for &w in mv.world_obs.words.iter() {
                        c.u64(w);
                    }
                    c.u32(mv.tag);
                    c.u16(mv.count);
                    c.u32(mv.t);
                }
            }
        }
        c.finish()
    }

    /// Decode a host sidecar written by [`LiveTraces::encode`].
    pub fn decode(bytes: &[u8]) -> Result<LiveTraces, DecodeError> {
        let mut r = Reader::new(bytes);
        if r.bytes()? != LIVE_TRACE_MAGIC {
            return Err(DecodeError);
        }
        let world_count = r.u32()? as usize;
        let mut traces = LiveTraces::new();
        for _ in 0..world_count {
            let name = String::from(r.str()?);
            let cap = r.u32()? as usize;
            let mut elig = Eligibility::new(cap);
            for side in 0..2 {
                let bit_count = r.u32()? as usize;
                for _ in 0..bit_count {
                    elig.bits[side].push(r.u32()? as usize);
                }
                let concept_count = r.u32()? as usize;
                for _ in 0..concept_count {
                    elig.concepts[side].push(r.u32()? as usize);
                }
                let move_count = r.u32()? as usize;
                for _ in 0..move_count {
                    let mut world_obs = Obs::ZERO;
                    for w in world_obs.words.iter_mut() {
                        *w = r.u64()?;
                    }
                    let tag = r.u32()?;
                    let count = r.u16()?;
                    let t = r.u32()?;
                    elig.moves[side].push(EligibleMove {
                        world_obs,
                        tag,
                        count,
                        t,
                    });
                }
            }
            traces.worlds.push((name, elig));
        }
        if !r.is_done() {
            return Err(DecodeError);
        }
        Ok(traces)
    }
}

/// Choose one action for `obs` under the mind's current beliefs.
///
/// `tags` is the stable tag of each legal action. The choice is written back
/// as an index into that slice. Learning does not happen here: the reward is
/// not known yet.
///
/// Negative-concept admission stays at the mind's current setting. The
/// caller turns `mind.config.admit_negative` on when that is wanted.
pub fn decide(
    mind: &mut Mind,
    world: &str,
    obs: &Obs,
    tags: &[u32],
    step: u64,
) -> Option<(u16, i64)> {
    decide_on(mind, live_world_id(world), world, obs, tags, step)
}

/// Like [`decide`], but the facet key is `id`.
pub fn decide_on(
    mind: &mut Mind,
    id: Digest,
    world: &str,
    obs: &Obs,
    tags: &[u32],
    step: u64,
) -> Option<(u16, i64)> {
    if tags.is_empty() || tags.len() > u16::MAX as usize {
        return None;
    }
    let facet_idx = ensure_facet(mind, id, world);
    let count = tags.len() as u16;
    let facet = &mind.facets[facet_idx];
    let scored = score_actions(facet, obs, count, |a| tags[a as usize], FeatureMode::Exact);
    let mut rng = SplitMix64::new(mind.seed ^ step.wrapping_mul(crate::splitmix::GOLDEN_GAMMA));
    let index = choose_action(&scored, &mut rng)?;
    Some((scored[index].action, scored[index].score))
}

/// Score one action and record it on the live eligibility trace.
pub fn decide_recording(
    mind: &mut Mind,
    traces: &mut LiveTraces,
    id: Digest,
    world: &str,
    obs: &Obs,
    tags: &[u32],
    step: u64,
) -> Option<(u16, i64)> {
    let (action, score) = decide_on(mind, id, world, obs, tags, step)?;
    record_decision(
        mind,
        traces,
        id,
        world,
        obs,
        tags[action as usize],
        tags.len() as u16,
        step,
    );
    Some((action, score))
}

/// Record one lived decision for later terminal credit.
// Eight parameters, every one of them load-bearing and already part of the
// published API: grouping them into a struct would break callers for a lint.
#[allow(clippy::too_many_arguments)]
pub fn record_decision(
    mind: &Mind,
    traces: &mut LiveTraces,
    id: Digest,
    world: &str,
    obs: &Obs,
    tag: u32,
    action_count: u16,
    step: u64,
) {
    let mut world_obs = *obs;
    world_obs.clear_action();
    let mut chosen = world_obs;
    chosen.write_action(tag, action_count);
    let mut bits = Vec::new();
    chosen.set_bits(&mut bits);
    let mut active = Vec::new();
    if let Some(facet) = mind.facet_of(&id) {
        for (i, concept) in facet.concepts.iter().enumerate() {
            if concept.active_on(&chosen) {
                active.push(i);
            }
        }
    }
    let cap = mind.config.elig_cap;
    traces.slot(world, cap).record(
        0,
        &bits,
        &active,
        EligibleMove {
            world_obs,
            tag,
            count: action_count,
            t: step.min(u64::from(u32::MAX)) as u32,
        },
    );
}

/// Count one lived outcome into the mind.
///
/// `reward` uses the same sign convention as a world step: positive, negative,
/// or zero for "lived, but no credit".
///
/// Negative-concept admission stays at the mind's current setting. The
/// caller turns `mind.config.admit_negative` on when that is wanted.
pub fn learn(mind: &mut Mind, world: &str, obs: &Obs, tag: u32, action_count: u16, reward: i16) {
    learn_on(
        mind,
        live_world_id(world),
        world,
        obs,
        tag,
        action_count,
        reward,
    );
}

/// Like [`learn`], but the facet key is `id`.
pub fn learn_on(
    mind: &mut Mind,
    id: Digest,
    world: &str,
    obs: &Obs,
    tag: u32,
    action_count: u16,
    reward: i16,
) {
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

/// Credit a terminal reward across the live eligibility trace, then clear it.
///
/// Immediate [`learn`] still counts the current step. This call is the
/// recency-weighted episode credit the session runner uses.
pub fn learn_terminal(
    mind: &mut Mind,
    traces: &mut LiveTraces,
    id: Digest,
    world: &str,
    reward: i16,
) {
    let facet_idx = ensure_facet(mind, id, world);
    let cfg: MindConfigRef = mind.config.as_ref();
    if let Some(elig) = traces.get(world) {
        let episode_len = elig.moves[0]
            .last()
            .map(|mv| mv.t.saturating_add(1))
            .unwrap_or(0);
        apply_terminal(
            &mut mind.facets[facet_idx],
            elig,
            0,
            reward,
            &cfg,
            episode_len,
        );
    }
    traces.clear(world);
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
    use super::{decide, decide_recording, learn, learn_terminal, live_world_id, LiveTraces};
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
        assert!(!mind.config.admit_negative);
    }

    #[test]
    fn live_learn_leaves_admit_negative_off() {
        let mut mind = Mind::blank(1);
        assert!(!mind.config.admit_negative);
        let mut obs = Obs::ZERO;
        obs.set(3);
        learn(&mut mind, "live-admit", &obs, 1, 2, 8);
        assert!(!mind.config.admit_negative);
        let _ = decide(&mut mind, "live-admit", &obs, &[1, 2], 0);
        assert!(!mind.config.admit_negative);
    }

    #[test]
    fn tag_one_lets_action_zero_be_preferred() {
        let mut mind = Mind::blank(1);
        let mut obs = Obs::ZERO;
        obs.set(3);
        let tags = [1u32, 2u32];
        for _ in 0..24 {
            learn(&mut mind, "live-tag0", &obs, tags[0], 2, 8);
        }
        let mut frozen = mind.clone();
        for step in 0..8u64 {
            let (action, _) = decide(&mut frozen, "live-tag0", &obs, &tags, step).unwrap();
            assert_eq!(action, 0, "step {step} chose {action}");
        }
    }

    #[test]
    fn a_terminal_reward_credits_earlier_live_decisions() {
        let mut mind = Mind::blank(1);
        let mut traces = LiveTraces::new();
        let mut obs = Obs::ZERO;
        obs.set(3);
        let tags = [1u32, 2u32];
        let id = live_world_id("delay");
        for step in 0..4u64 {
            let (action, _) =
                decide_recording(&mut mind, &mut traces, id, "delay", &obs, &tags, step).unwrap();
            learn_on_zero(&mut mind, id, &obs, tags[action as usize]);
        }
        assert_eq!(traces.recorded("delay"), 4);
        let before = mind.facets[0].bit_pos[3];
        learn_terminal(&mut mind, &mut traces, id, "delay", 33);
        assert!(mind.facets[0].bit_pos[3] > before);
        assert_eq!(traces.recorded("delay"), 0);
        let encoded = traces.encode();
        let decoded = LiveTraces::decode(&encoded).unwrap();
        assert_eq!(decoded.recorded("delay"), 0);
    }

    fn learn_on_zero(mind: &mut Mind, id: plato_room_core::Digest, obs: &Obs, tag: u32) {
        super::learn_on(mind, id, "delay", obs, tag, 2, 0);
    }
}
