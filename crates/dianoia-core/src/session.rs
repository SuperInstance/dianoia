//! The session runner: one episode of one mind in one world.
//!
//! A session is the atomic unit of a mind's life:
//!
//! 1. observe the world's bits,
//! 2. score every legal action against the facet's current beliefs,
//! 3. choose deterministically (grid argmax, seeded tie-break),
//! 4. speak the reason and commit to it with a salted SHA-256,
//! 5. act, then let the outcome grow the facet,
//! 6. repeat until the world is done, quiet, or the step cap fires.
//!
//! Sparse worlds credit whole episodes: every step records its bits and
//! concepts into an eligibility trace, and the terminal reward is paid
//! through it (zero-sum worlds pay the opponent the negated credit).
//! Dense worlds learn per step instead. The mind supports both in one
//! loop because it never sees the reward structure, only outcomes.
//!
//! Everything is a pure function of `(mind, world, config)`: the same mind,
//! the same seeded world and the same mode replay the same episode, the same
//! reasons, the same commitments and leave the same grown mind.

use alloc::string::String;
use alloc::vec::Vec;
use plato_room_core::{Canonical, Commitment, Digest};

use crate::bits::Obs;
use crate::learn::{apply_terminal, learn_step, Eligibility, EligibleMove, SeenStep};
use crate::mind::Mind;
use crate::policy::{choose_action, score_actions, FeatureMode, ScoredAction};
use crate::reason::explain;
use crate::splitmix::{SplitMix64, GOLDEN_GAMMA};
use crate::world::World;

/// Default cap on the number of steps in one session.
pub const DEFAULT_MAX_STEPS: u32 = 200;

/// How a session ended.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Termination {
    /// The world declared the episode over after an action.
    WorldDone,
    /// The world offered no legal action.
    WorldQuiet,
    /// The step cap fired first.
    StepCap,
}

impl Termination {
    /// The termination name.
    pub const fn name(self) -> &'static str {
        match self {
            Termination::WorldDone => "world-done",
            Termination::WorldQuiet => "world-quiet",
            Termination::StepCap => "step-cap",
        }
    }
}

/// Configuration of one session.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SessionConfig {
    /// Maximum number of steps (further clamped by the world's own cap).
    pub max_steps: u32,
    /// The feature mode of the decision head.
    pub mode: FeatureMode,
    /// Whether the mind learns during the session. A frozen session
    /// (`learn: false`) is an evaluation: the same mind replays with a
    /// fixed identity.
    pub learn: bool,
}

impl Default for SessionConfig {
    fn default() -> Self {
        SessionConfig {
            max_steps: DEFAULT_MAX_STEPS,
            mode: FeatureMode::Exact,
            learn: true,
        }
    }
}

/// One recorded step of a session.
#[derive(Clone, Debug)]
pub struct StepRecord {
    /// Step index, 0-based.
    pub step: u32,
    /// The action index handed to the world.
    pub action: u16,
    /// The world's stable tag of the chosen action.
    pub tag: u32,
    /// The chosen action's score.
    pub score: i64,
    /// The reason text, from the closed grammar.
    pub reason: String,
    /// The per-step commitment salt.
    pub salt: [u8; 32],
    /// The published commitment `SHA-256(salt || reason)`.
    pub commitment: Digest,
    /// The immediate reward the world returned.
    pub reward: i16,
    /// True when the world ended the episode on this step.
    pub terminal: bool,
    /// Ids of the concepts active on the chosen observation.
    pub active: Vec<usize>,
}

/// The result of one session.
#[derive(Clone, Debug)]
pub struct SessionReport {
    /// Every step, in order.
    pub records: Vec<StepRecord>,
    /// How the session ended.
    pub termination: Termination,
    /// Steps taken.
    pub steps: u32,
    /// Sum of the immediate rewards.
    pub total_reward: i64,
    /// The mind's identity before the session.
    pub identity_before: Digest,
    /// The mind's identity after the session (equal when frozen).
    pub identity_after: Digest,
    /// Concept count before the session.
    pub concepts_before: usize,
    /// Concept count after the session.
    pub concepts_after: usize,
    /// Digest over the whole transcript.
    pub transcript: Digest,
    /// The feature mode the session ran in.
    pub mode: FeatureMode,
}

/// Derive the per-step commitment salt.
///
/// The salt is a pure function of `(mind seed, world identity, step)`, so a
/// replay reproduces every commitment. It is drawn from SplitMix64, exactly
/// like the deterministic salt source of the PLATO room and the per-ply
/// salts of the tiny chess agent.
pub fn derive_salt(seed: u64, world: &Digest, step: u32) -> [u8; 32] {
    let wb = world.as_bytes();
    let world_word = u64::from_le_bytes([wb[0], wb[1], wb[2], wb[3], wb[4], wb[5], wb[6], wb[7]]);
    let mut rng =
        SplitMix64::new(seed ^ world_word ^ ((u64::from(step) + 1).wrapping_mul(GOLDEN_GAMMA)));
    let mut out = [0u8; 32];
    for chunk in out.chunks_mut(8) {
        let v = rng.next_u64().to_le_bytes();
        chunk.copy_from_slice(&v[..chunk.len()]);
    }
    out
}

/// The per-step mixer seed: the mind's seed, the world and the step.
fn step_seed(seed: u64, world: &Digest, step: u32) -> u64 {
    let wb = world.as_bytes();
    let world_word = u64::from_le_bytes([wb[0], wb[1], wb[2], wb[3], wb[4], wb[5], wb[6], wb[7]]);
    seed ^ world_word ^ ((u64::from(step) + 1).wrapping_mul(GOLDEN_GAMMA))
}

/// Digest over a whole transcript.
///
/// Per step: the step index, the action, the tag, the score, the reason and
/// the published commitment.
pub fn transcript_digest(records: &[StepRecord]) -> Digest {
    let mut c = Canonical::new();
    for r in records {
        c.u32(r.step);
        c.u16(r.action);
        c.u32(r.tag);
        c.u64(r.score as u64);
        c.str(&r.reason);
        c.digest_bytes(&r.commitment);
    }
    c.digest()
}

/// Run one session of a mind in a world.
///
/// The world must already be at its episode start. The mind's facet is
/// created on first contact (the moment understanding of this world
/// begins), and the session's terminal credit — if learning is on and the
/// world pays a terminal reward — is applied to the eligibility trace.
pub fn run_session(world: &mut dyn World, mind: &mut Mind, cfg: &SessionConfig) -> SessionReport {
    let identity_before = mind.identity_digest();
    let concepts_before = mind.concept_count();

    // First contact (or reunion) with the world: find the facet.
    let world_id = world.id();
    let facet_idx = {
        match mind.facets.iter().position(|f| f.world == world_id) {
            Some(i) => i,
            None => {
                mind.facets.push(crate::facet::Facet::new(
                    world_id,
                    world.name(),
                    mind.config.concept_budget,
                ));
                mind.facets.len() - 1
            }
        }
    };

    let cap = cfg.max_steps.min(world.max_steps());
    let mut records = Vec::new();
    let mut total_reward = 0i64;
    let mut elig = Eligibility::new(mind.config.elig_cap);
    let mut step: u32 = 0;
    let mut ended: Option<Termination> = None;
    // Whether this world's terminal reward is an episode outcome worth an
    // eligibility credit (declared by the world itself).
    let outcome_terminal = world.terminal_is_outcome();

    let growth = mind.config.as_ref();

    while step < cap {
        let count = world.action_count();
        if count == 0 {
            ended = Some(Termination::WorldQuiet);
            break;
        }

        // Decide.
        let mut obs = Obs::ZERO;
        world.observe(&mut obs);
        obs.clear_action();
        let facet = &mind.facets[facet_idx];
        let scored: Vec<ScoredAction> =
            score_actions(facet, &obs, count, |a| world.action_tag(a), cfg.mode);
        let mut rng = SplitMix64::new(step_seed(mind.seed, &world_id, step));
        let index = match choose_action(&scored, &mut rng) {
            Some(i) => i,
            None => {
                ended = Some(Termination::WorldQuiet);
                break;
            }
        };
        let chosen = scored[index].clone();

        // Speak, before acting: the reason is decide-time knowledge.
        let mut chosen_obs = obs;
        chosen_obs.clear_action();
        chosen_obs.write_action(chosen.tag, count);
        let reason = explain(&mind.facets[facet_idx], &chosen_obs, &chosen, step).render();
        let salt = derive_salt(mind.seed, &world_id, step);
        let commitment = Commitment::new(salt, &reason).digest;

        // Record the eligibility of this decision for terminal credit,
        // under the side that is making it.
        if cfg.learn {
            let mut bits = Vec::new();
            chosen_obs.set_bits(&mut bits);
            elig.record(
                world.mover(),
                &bits,
                &chosen.active,
                EligibleMove {
                    world_obs: obs,
                    tag: chosen.tag,
                    count,
                    t: step,
                },
            );
        }

        // Act.
        let result = world.act(chosen.action);
        total_reward += i64::from(result.reward);

        // Learn from the immediate outcome. Every step advances the facet
        // (a step was lived); a zero reward counts nothing else.
        if cfg.learn {
            let seen = SeenStep {
                world_obs: obs,
                tag: chosen.tag,
                count,
                active: chosen.active.clone(),
            };
            learn_step(&mut mind.facets[facet_idx], &seen, result.reward, &growth);
        }

        records.push(StepRecord {
            step,
            action: chosen.action,
            tag: chosen.tag,
            score: chosen.score,
            reason,
            salt,
            commitment,
            reward: result.reward,
            terminal: result.terminal,
            active: chosen.active.clone(),
        });
        step += 1;

        if result.terminal {
            // Terminal credit through the episode's eligibility trace.
            if cfg.learn && outcome_terminal && result.reward != 0 {
                let mover = world.last_mover();
                apply_terminal(
                    &mut mind.facets[facet_idx],
                    &elig,
                    mover,
                    result.reward,
                    &growth,
                    step + 1,
                );
                if world.sides() == 2 {
                    let opponent = 1 - mover;
                    apply_terminal(
                        &mut mind.facets[facet_idx],
                        &elig,
                        opponent,
                        -result.reward,
                        &growth,
                        step + 1,
                    );
                }
            }
            ended = Some(Termination::WorldDone);
            break;
        }
    }

    let identity_after = mind.identity_digest();
    SessionReport {
        transcript: transcript_digest(&records),
        termination: ended.unwrap_or(Termination::StepCap),
        steps: step,
        total_reward,
        identity_before,
        identity_after,
        concepts_before,
        concepts_after: mind.concept_count(),
        records,
        mode: cfg.mode,
    }
}

#[cfg(test)]
mod tests {
    use super::{derive_salt, run_session, transcript_digest, SessionConfig, Termination};
    use crate::bits::Obs;
    use crate::mind::Mind;
    use crate::policy::FeatureMode;
    use crate::world::{world_id, Step, World};

    /// A tiny two-action world: action 0 pays +1 forever, action 1 pays -1.
    struct Kind;

    impl World for Kind {
        fn id(&self) -> plato_room_core::Digest {
            world_id("kind", 1, &[])
        }
        fn name(&self) -> &str {
            "kind"
        }
        fn observe(&self, _out: &mut Obs) {}
        fn action_count(&self) -> u16 {
            2
        }
        fn action_tag(&self, a: u16) -> u32 {
            // One-hot tags: action 0 -> bit 0, action 1 -> bit 1.
            1u32 << a
        }
        fn act(&mut self, action: u16) -> Step {
            Step::reward(if action == 0 { 1 } else { -1 })
        }
        fn max_steps(&self) -> u32 {
            8
        }
    }

    fn cfg(learn: bool) -> SessionConfig {
        SessionConfig {
            max_steps: 8,
            mode: FeatureMode::Exact,
            learn,
        }
    }

    #[test]
    fn a_session_runs_to_the_world_cap() {
        let mut world = Kind;
        let mut mind = Mind::blank(1);
        let report = run_session(&mut world, &mut mind, &cfg(true));
        assert_eq!(report.steps, 8);
        assert_eq!(report.termination, Termination::StepCap);
        assert_eq!(report.records.len(), 8);
    }

    #[test]
    fn learning_grows_the_identity_and_frozen_does_not() {
        let mut world = Kind;
        let mut mind = Mind::blank(1);
        let r1 = run_session(&mut world, &mut mind, &cfg(true));
        assert_ne!(r1.identity_before, r1.identity_after);
        let frozen_before = mind.identity_digest();
        let r2 = run_session(&mut world, &mut mind, &cfg(false));
        assert_eq!(r2.identity_before, r2.identity_after);
        assert_eq!(r2.identity_before, frozen_before);
    }

    #[test]
    fn the_mind_converges_on_the_kind_action() {
        // The kind action's tag bit earns positive evidence until it wins.
        let mut world = Kind;
        let mut mind = Mind::blank(11);
        for _ in 0..40 {
            let _ = run_session(&mut world, &mut mind, &cfg(true));
        }
        let facet = mind.facet_of(&world_id("kind", 1, &[])).unwrap();
        let good = crate::bits::ACTION_BASE; // tag bit of action 0
        assert!(facet.bit_w[good] > 0);
        let bad = crate::bits::ACTION_BASE + 1;
        assert!(facet.bit_w[bad] < 0);
        // A frozen replay now prefers action 0 in every step.
        let r = run_session(&mut world, &mut mind, &cfg(false));
        assert_eq!(r.total_reward, 8);
        assert!(r.records.iter().all(|rec| rec.action == 0));
    }

    #[test]
    fn reasons_and_commitments_are_reproducible() {
        let run = || {
            let mut world = Kind;
            let mut mind = Mind::blank(5);
            let r = run_session(&mut world, &mut mind, &cfg(true));
            (r.transcript, r.records[0].salt, r.records[0].commitment)
        };
        let (t1, s1, c1) = run();
        let (t2, s2, c2) = run();
        assert_eq!(t1, t2);
        assert_eq!(s1, s2);
        assert_eq!(c1, c2);
    }

    #[test]
    fn salts_depend_on_the_world_and_the_step() {
        let a = world_id("a", 1, &[]);
        let b = world_id("b", 1, &[]);
        assert_ne!(derive_salt(9, &a, 0), derive_salt(9, &b, 0));
        assert_ne!(derive_salt(9, &a, 0), derive_salt(9, &a, 1));
        assert_ne!(derive_salt(9, &a, 0), derive_salt(8, &a, 0));
    }

    #[test]
    fn an_empty_transcript_digests_to_a_value() {
        let d = transcript_digest(&[]);
        assert_eq!(d.to_hex().len(), 64);
    }

    /// A two-action world that keeps the default `action_tag`.
    struct DefaultTag;

    impl World for DefaultTag {
        fn id(&self) -> plato_room_core::Digest {
            world_id("default-tag", 1, &[])
        }
        fn name(&self) -> &str {
            "default-tag"
        }
        fn observe(&self, out: &mut Obs) {
            out.set(0);
        }
        fn action_count(&self) -> u16 {
            2
        }
        fn act(&mut self, action: u16) -> Step {
            Step::reward(if action == 0 { 1 } else { -1 })
        }
        fn max_steps(&self) -> u32 {
            8
        }
    }

    #[test]
    fn a_world_keeping_the_default_can_count_action_0() {
        let world = DefaultTag;
        assert_eq!(world.action_tag(0), 1);
        assert_ne!(world.action_tag(0), 0);
        let mut mind = Mind::blank(1);
        let mut world = DefaultTag;
        let _ = run_session(&mut world, &mut mind, &cfg(true));
        let facet = mind.facet_of(&world_id("default-tag", 1, &[])).unwrap();
        // Default tag 1 writes action bit 448. A counted action 0 moves it.
        let counted =
            facet.bit_pos[crate::bits::ACTION_BASE] + facet.bit_neg[crate::bits::ACTION_BASE];
        assert!(counted > 0, "action 0 left bit 448 uncounted");
    }
}
