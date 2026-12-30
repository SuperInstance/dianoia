//! Run one session of a mind in a world and print it.
//!
//! Usage:
//!
//! ```text
//! dianoia-session --world grid --seed 1 [--steps N] [--mode exact|ternary]
//!                 [--frozen] [--mind PATH] [--save PATH]
//! ```
//!
//! `--frozen` disables learning: the session is an evaluation and the
//! mind's identity does not move. `--mind PATH` loads a mind file before
//! the session; `--save PATH` writes it after (default: no file I/O).

use dianoia_core::policy::FeatureMode;
use dianoia_core::session::{run_session, SessionConfig};
use dianoia_host::{load_mind, print_session, save_mind, world_by_name, Args};

fn main() {
    let args = Args::parse(std::env::args().skip(1));
    let world_name = args.get("world").unwrap_or("grid");
    let seed = args.get_u64("seed").unwrap_or(1);
    let wseed = args.get_u64("wseed").unwrap_or(seed);
    let mode = args
        .get("mode")
        .and_then(FeatureMode::from_name)
        .unwrap_or(FeatureMode::Exact);
    let max_steps = args
        .get_u32("steps")
        .unwrap_or(dianoia_core::session::DEFAULT_MAX_STEPS);
    let mut world = match world_by_name(world_name, wseed) {
        Some(w) => w,
        None => {
            eprintln!(
                "unknown world {world_name:?}; known: {}",
                dianoia_host::WORLD_NAMES.join(", ")
            );
            std::process::exit(2);
        }
    };
    let mut mind = match load_mind(args.get("mind"), seed) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("mind load failed: {e}");
            std::process::exit(2);
        }
    };
    let cfg = SessionConfig {
        max_steps,
        mode,
        learn: !args.has("frozen"),
    };
    let report = run_session(world.as_mut(), &mut mind, &cfg);
    print_session(&report);
    if let Some(path) = args.get("save") {
        if let Err(e) = save_mind(&mind, path) {
            eprintln!("mind save failed: {e}");
            std::process::exit(2);
        }
        eprintln!("mind saved to {path}");
    }
}
