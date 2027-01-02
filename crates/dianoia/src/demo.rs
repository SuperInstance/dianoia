//! The proof-of-concept measurement.
//!
//! A blank mind is frozen and scored on fresh episodes. The same mind then
//! trains, is frozen again, and is scored on the same episodes. The reward
//! sums are integers. A higher trained sum is the visible effect of the
//! counting. The identity digest moves because the mind's evidence moved.

use dianoia_core::mind::MAX_CANDIDATE_SLOTS;
use dianoia_core::session::{run_session, SessionConfig};
use dianoia_core::{Mind, CAND_SLOTS};
use dianoia_host::world_by_name;

/// Worlds the demo and the `dianoia` command can open.
pub const WORLD_NAMES: &[&str] = dianoia_host::WORLD_NAMES;

/// How to run one demonstration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DemoConfig {
    /// World name: `grid`, `bandit`, `sequence`, `ttt`, or `chess`.
    pub world: String,
    /// Mind seed and, for seeded worlds, the training world seed.
    pub seed: u64,
    /// Training sessions. Each session is one episode.
    pub sessions: u32,
    /// Frozen episodes scored before and after training.
    pub evals: u32,
    /// Candidate cache slots per facet. More slots keep more half-counted conjunctions.
    pub candidate_slots: usize,
}

impl DemoConfig {
    /// The short proof: a bandit, twenty training sessions, eight evals.
    pub fn bandit() -> Self {
        DemoConfig {
            world: "bandit".into(),
            seed: 1,
            sessions: 20,
            evals: 8,
            candidate_slots: CAND_SLOTS,
        }
    }

    /// Default session count for a world, long enough for the effect to show.
    pub fn for_world(world: &str) -> Self {
        let sessions = match world {
            "bandit" => 20,
            "sequence" | "grid" => 30,
            "ttt" => 40,
            "chess" => 8,
            _ => 20,
        };
        DemoConfig {
            world: world.into(),
            seed: 1,
            sessions,
            evals: 8,
            candidate_slots: CAND_SLOTS,
        }
    }
}

/// What one demonstration measured.
#[derive(Clone, Debug)]
pub struct DemoReport {
    /// World that was trained.
    pub world: String,
    /// Seed used for the mind and the training world.
    pub seed: u64,
    /// Training sessions that ran.
    pub sessions: u32,
    /// Frozen episodes in each evaluation.
    pub evals: u32,
    /// Sum of rewards of the blank frozen mind.
    pub baseline_reward_sum: i64,
    /// Sum of rewards of the trained frozen mind, same episodes.
    pub trained_reward_sum: i64,
    /// Identity digest before any training.
    pub identity_before: String,
    /// Identity digest after training.
    pub identity_after: String,
    /// Decision steps the trained mind has lived.
    pub steps: u64,
    /// Concepts the trained mind has admitted.
    pub concepts: usize,
    /// Positive outcomes counted on the trained facet.
    pub outcomes_pos: u32,
    /// Negative outcomes counted on the trained facet.
    pub outcomes_neg: u32,
    /// Games that ended decisively, for zero-sum worlds. `None` otherwise.
    pub baseline_decisive: Option<u32>,
    /// Decisive games after training, for zero-sum worlds.
    pub trained_decisive: Option<u32>,
    /// The trained mind, ready to save.
    pub mind: Mind,
}

impl DemoReport {
    /// True when the trained mind scored strictly more than the blank mind.
    ///
    /// For a zero-sum world the useful change is fewer decisive games, so
    /// this returns true when the trained decisive count is lower.
    pub fn improved(&self) -> bool {
        match (self.baseline_decisive, self.trained_decisive) {
            (Some(before), Some(after)) => after < before,
            _ => self.trained_reward_sum > self.baseline_reward_sum,
        }
    }

    /// Stable `key value` lines. Agents can split each line on the first space.
    pub fn lines(&self) -> Vec<String> {
        let mut out = vec![
            format!("world {}", self.world),
            format!("seed {}", self.seed),
            format!("sessions {}", self.sessions),
            format!("evals {}", self.evals),
            format!("baseline-reward-sum {}", self.baseline_reward_sum),
            format!("trained-reward-sum {}", self.trained_reward_sum),
            format!("identity-before {}", self.identity_before),
            format!("identity-after {}", self.identity_after),
            format!("outcomes {}-{}", self.outcomes_pos, self.outcomes_neg),
            format!("steps {}", self.steps),
            format!("concepts {}", self.concepts),
            format!("improved {}", if self.improved() { "yes" } else { "no" }),
        ];
        if let (Some(before), Some(after)) = (self.baseline_decisive, self.trained_decisive) {
            out.push(format!("baseline-decisive {before}"));
            out.push(format!("trained-decisive {after}"));
        }
        out
    }
}

/// Train one mind and measure it against its own blank start.
pub fn run_demo(cfg: &DemoConfig) -> Result<DemoReport, String> {
    if world_by_name(&cfg.world, cfg.seed).is_none() {
        return Err(format!(
            "unknown world {:?}; known: {}",
            cfg.world,
            WORLD_NAMES.join(", ")
        ));
    }
    if cfg.evals == 0 {
        return Err("evals must be at least 1".into());
    }
    if !(1..=MAX_CANDIDATE_SLOTS).contains(&cfg.candidate_slots) {
        return Err(format!(
            "candidate slots must be 1 to {MAX_CANDIDATE_SLOTS}"
        ));
    }

    let zero_sum = matches!(cfg.world.as_str(), "ttt" | "chess");
    let mut blank = Mind::blank(cfg.seed);
    blank.config.candidate_slots = cfg.candidate_slots;
    let identity_before = blank.identity_hex();
    let (baseline_reward_sum, baseline_decisive) =
        evaluate(&cfg.world, cfg.seed, &blank, cfg.evals, zero_sum);

    let mut mind = blank.clone();
    let train_cfg = SessionConfig {
        learn: true,
        ..SessionConfig::default()
    };
    for session in 0..cfg.sessions {
        let mut world = world_by_name(&cfg.world, cfg.seed).expect("world checked");
        world.begin_episode(u64::from(session));
        let _ = run_session(world.as_mut(), &mut mind, &train_cfg);
    }

    let (trained_reward_sum, trained_decisive) =
        evaluate(&cfg.world, cfg.seed, &mind, cfg.evals, zero_sum);

    let (outcomes_pos, outcomes_neg) = world_by_name(&cfg.world, cfg.seed)
        .and_then(|world| {
            mind.facet_of(&world.id())
                .map(|facet| (facet.pos_total, facet.neg_total))
        })
        .unwrap_or((0, 0));

    Ok(DemoReport {
        world: cfg.world.clone(),
        seed: cfg.seed,
        sessions: cfg.sessions,
        evals: cfg.evals,
        baseline_reward_sum,
        trained_reward_sum,
        identity_before,
        identity_after: mind.identity_hex(),
        steps: mind.step_count(),
        concepts: mind.concept_count(),
        outcomes_pos,
        outcomes_neg,
        baseline_decisive,
        trained_decisive,
        mind,
    })
}

/// Score a frozen mind. The grid changes layout every episode; other worlds
/// keep the training structure and change only the episode.
fn evaluate(
    world_name: &str,
    seed: u64,
    mind: &Mind,
    evals: u32,
    zero_sum: bool,
) -> (i64, Option<u32>) {
    let frozen = SessionConfig {
        learn: false,
        ..SessionConfig::default()
    };
    let mut total = 0i64;
    let mut decisive = 0u32;
    for i in 0..u64::from(evals) {
        let mut probe = mind.clone();
        let wseed = if world_name == "grid" {
            seed + 1_000_000 + i * 13
        } else {
            seed
        };
        let mut world = world_by_name(world_name, wseed).expect("world checked");
        world.begin_episode(100_000 + i);
        let report = run_session(world.as_mut(), &mut probe, &frozen);
        total += report.total_reward;
        if report.total_reward != 0 {
            decisive += 1;
        }
    }
    (total, zero_sum.then_some(decisive))
}
