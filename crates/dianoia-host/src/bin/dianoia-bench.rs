//! Measure the game-time budget and the growth of understanding.
//!
//! Usage:
//!
//! ```text
//! dianoia-bench --world grid --train 200 --eval-every 40 --evals 10 --seed 1
//!               [--mode exact|ternary] [--timing-steps N]
//! ```
//!
//! Two protocols, one run:
//!
//! 1. **Learning curve.** One mind trains over `--train` sessions (each a
//!    fresh episode of the world, seed advancing so the episodes differ),
//!    and every `--eval-every` sessions it is frozen and run `--evals`
//!    times on unseen episodes. The printed table is the reward of the
//!    frozen mind across training: the honest measure of whether (and how
//!    fast) understanding develops, against a blank mind's baseline.
//! 2. **Timing.** `--timing-steps N` measures decisions per second of a
//!    trained mind in the world (one session, frozen, `N` steps).
//!
//! All numbers are printed as `key value` lines so a run can be diffed.

use std::time::Instant;

use dianoia_core::policy::FeatureMode;
use dianoia_core::session::{run_session, SessionConfig};
use dianoia_core::Mind;
use dianoia_host::Args;

fn main() {
    let args = Args::parse(std::env::args().skip(1));
    let world_name = args.get("world").unwrap_or("grid");
    let seed = args.get_u64("seed").unwrap_or(1);
    let wseed = args.get_u64("wseed").unwrap_or(1);
    let train = args.get_u32("train").unwrap_or(200);
    let eval_every = args.get_u32("eval-every").unwrap_or(40);
    let evals = args.get_u32("evals").unwrap_or(10);
    let mode = args
        .get("mode")
        .and_then(FeatureMode::from_name)
        .unwrap_or(FeatureMode::Exact);
    let timing_steps = args.get_u32("timing-steps").unwrap_or(200);
    let maker = match world_maker(world_name) {
        Some(m) => m,
        None => {
            eprintln!(
                "unknown world {world_name:?}; known: {}",
                dianoia_host::WORLD_NAMES.join(", ")
            );
            std::process::exit(2);
        }
    };

    let mut mind = Mind::blank(seed);
    let train_cfg = SessionConfig {
        max_steps: dianoia_core::session::DEFAULT_MAX_STEPS,
        mode,
        learn: true,
    };
    let frozen_cfg = SessionConfig {
        max_steps: dianoia_core::session::DEFAULT_MAX_STEPS,
        mode,
        learn: false,
    };

    println!("world {world_name}");
    println!("mode {}", mode.name());
    println!("train {train} eval-every {eval_every} evals {evals}");

    // Baseline: a blank mind, frozen, on fresh episodes.
    let zero_sum = matches!(world_name, "ttt" | "chess");
    let baseline = evaluate(
        &maker,
        &Mind::blank(seed),
        &frozen_cfg,
        EvalPlan {
            base_wseed: eval_wseed(world_name, wseed, 1_000_000),
            evals,
            episode_base: 100_000,
            vary_wseed: world_name == "grid",
            zero_sum,
        },
    );
    println!("baseline-reward {:.2}", baseline.reward);
    if let Some(d) = baseline.decisive {
        println!("baseline-decisive-rate {d:.2}");
    }

    let mut curve: Vec<(u32, f64)> = Vec::new();
    for done in 0..train {
        let mut world = maker(wseed);
        world.begin_episode(u64::from(done));
        let _ = run_session(world.as_mut(), &mut mind, &train_cfg);
        if (done + 1) % eval_every == 0 {
            let summary = evaluate(
                &maker,
                &mind,
                &frozen_cfg,
                EvalPlan {
                    base_wseed: eval_wseed(world_name, wseed, 2_000_000 + u64::from(done)),
                    evals,
                    episode_base: 200_000 + u64::from(done),
                    vary_wseed: world_name == "grid",
                    zero_sum,
                },
            );
            curve.push((done + 1, summary.reward));
            if let Some(d) = summary.decisive {
                println!(
                    "after {:>5} sessions reward {:.2} decisive-rate {d:.2} concepts {}",
                    done + 1,
                    summary.reward,
                    mind.concept_count()
                );
            } else {
                println!(
                    "after {:>5} sessions reward {:.2} concepts {}",
                    done + 1,
                    summary.reward,
                    mind.concept_count()
                );
            }
        }
    }
    println!("final-identity {}", mind.identity_digest().to_hex());
    println!("final-concepts {}", mind.concept_count());
    println!("final-steps {}", mind.step_count());

    // Timing: one frozen session of a trained mind.
    let start = Instant::now();
    let mut world = maker(wseed);
    world.begin_episode(u64::from(timing_steps) * 11 + 3);
    let report = run_session(world.as_mut(), &mut mind, &frozen_cfg);
    let elapsed = start.elapsed();
    let micros = elapsed.as_micros().max(1);
    println!(
        "timing-steps {} micros {} per-step-micros {:.2} decisions-per-second {:.0}",
        report.steps,
        micros,
        micros as f64 / report.steps as f64,
        1_000_000.0_f64 * report.steps as f64 / micros as f64
    );
    println!(
        "timing-termination {} timing-reward {}",
        report.termination.name(),
        report.total_reward
    );
}

/// Frozen evaluation summary: mean reward, and the decisive rate for
/// zero-sum self-play worlds (a shared mind improving both sides should
/// drive the game toward its game-theoretic value — for tic-tac-toe, a
/// draw in every game).
#[derive(Clone, Copy, Debug, Default)]
struct EvalSummary {
    reward: f64,
    decisive: Option<f64>,
}

/// The knobs of one frozen evaluation run.
#[derive(Clone, Copy)]
struct EvalPlan {
    /// World seed base for the episodes.
    base_wseed: u64,
    /// Number of episodes.
    evals: u32,
    /// First episode index (episodes differ, structures do not).
    episode_base: u64,
    /// Whether the world seed should vary per episode (the grid's layouts).
    vary_wseed: bool,
    /// Whether the world is zero-sum self-play (report the decisive rate).
    zero_sum: bool,
}

/// Average frozen evaluation over a plan's fresh episodes.
///
/// For structure-keyed worlds (bandit, sequence) the episodes come from
/// the same structure the mind trained on: retention. For the grid the
/// episodes are fresh trap layouts — the facet is keyed by the shared
/// observation semantics, so this measures transfer across layouts.
fn evaluate(
    maker: &dyn Fn(u64) -> Box<dyn dianoia_core::world::World>,
    mind: &Mind,
    cfg: &SessionConfig,
    plan: EvalPlan,
) -> EvalSummary {
    let EvalPlan {
        base_wseed,
        evals,
        episode_base,
        vary_wseed,
        zero_sum,
    } = plan;
    let mut total = 0i64;
    let mut zero = 0u32;
    for i in 0..u64::from(evals) {
        let mut m = mind.clone();
        // The grid varies its layout per episode (its facet transfers by
        // shared semantics); structure-keyed worlds keep one seed and vary
        // only the episode.
        let wseed_i = if vary_wseed {
            base_wseed + i * 13
        } else {
            base_wseed
        };
        let mut world = maker(wseed_i);
        world.begin_episode(episode_base + i);
        let report = run_session(world.as_mut(), &mut m, cfg);
        total += report.total_reward;
        if report.total_reward == 0 {
            zero += 1;
        }
    }
    EvalSummary {
        reward: total as f64 / evals as f64,
        decisive: if zero_sum {
            Some(1.0 - zero as f64 / evals as f64)
        } else {
            None
        },
    }
}

/// The world seed evaluation should use: fresh layouts for the grid (the
/// facet transfers by shared semantics), the trained structure for
/// worlds whose structure is their identity.
fn eval_wseed(name: &str, wseed: u64, offset: u64) -> u64 {
    match name {
        "grid" => wseed.wrapping_add(offset),
        _ => wseed,
    }
}

fn world_maker(name: &str) -> Option<fn(u64) -> Box<dyn dianoia_core::world::World>> {
    match name {
        "grid" => Some(|s| Box::new(dianoia_worlds::GridWorld::new(s))),
        "bandit" => Some(|s| Box::new(dianoia_worlds::Bandit::new(s))),
        "sequence" => Some(|s| Box::new(dianoia_worlds::Sequence::new(s))),
        "ttt" => Some(|_| Box::new(dianoia_worlds::TicTacToe::new())),
        "chess" => Some(|_| Box::new(dianoia_worlds::ChessWorld::new())),
        _ => None,
    }
}
