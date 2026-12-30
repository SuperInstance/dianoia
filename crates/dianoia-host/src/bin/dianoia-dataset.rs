//! Write a dataset of sessions: one JSONL row per decided step.
//!
//! Usage:
//!
//! ```text
//! dianoia-dataset --world grid --wseed 1 --sessions 20 --seed 7
//!                 [--mode exact|ternary] [--mind PATH] [--out dataset.jsonl]
//! ```
//!
//! The mind persists across the sessions of the run (and from `--mind`, if
//! given), so the rows show a single mind's understanding developing over
//! consecutive episodes. Each row carries everything a later analysis
//! needs: the observation bits, the chosen action and its score, the reason
//! text, the commitment, the reward, the active concepts, and the mind's
//! identity after the session that step belonged to.

use std::io::Write;

use dianoia_core::json::Json;
use dianoia_core::policy::FeatureMode;
use dianoia_core::session::{run_session, SessionConfig, DEFAULT_MAX_STEPS};
use dianoia_host::{load_mind, world_by_name, Args};

fn main() {
    let args = Args::parse(std::env::args().skip(1));
    let world_name = args.get("world").unwrap_or("grid");
    let seed = args.get_u64("seed").unwrap_or(7);
    let wseed = args.get_u64("wseed").unwrap_or(1);
    let sessions = args.get_u32("sessions").unwrap_or(20);
    let mode = args
        .get("mode")
        .and_then(FeatureMode::from_name)
        .unwrap_or(FeatureMode::Exact);
    let out_path = args.get("out").unwrap_or("dataset.jsonl");
    let mut mind = match load_mind(args.get("mind"), seed) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("mind load failed: {e}");
            std::process::exit(2);
        }
    };
    let mut file = std::fs::File::create(out_path).unwrap_or_else(|e| {
        eprintln!("cannot create {out_path}: {e}");
        std::process::exit(2);
    });
    let cfg = SessionConfig {
        max_steps: DEFAULT_MAX_STEPS,
        mode,
        learn: true,
    };
    let save_path = args.get("save");
    for session in 0..sessions {
        // One structure, one facet: every session is a fresh episode of
        // the same world, so the mind's understanding accumulates.
        let mut world = world_by_name(world_name, wseed).expect("the constructor matched above");
        world.begin_episode(u64::from(session));
        let report = run_session(world.as_mut(), &mut mind, &cfg);
        let identity = report.identity_after.to_hex();
        for r in &report.records {
            let row = Json::obj(vec![
                ("world", Json::string(world_name)),
                ("session", Json::UInt(u64::from(session))),
                ("step", Json::UInt(u64::from(r.step))),
                ("action", Json::UInt(u64::from(r.action))),
                ("tag", Json::UInt(u64::from(r.tag))),
                ("score", Json::Int(r.score)),
                ("reward", Json::Int(i64::from(r.reward))),
                ("terminal", Json::Bool(r.terminal)),
                ("reason", Json::string(r.reason.clone())),
                ("commitment", Json::string(r.commitment.to_hex())),
                ("salt", Json::string(hex_salt(&r.salt))),
                (
                    "active_concepts",
                    Json::Array(
                        r.active
                            .iter()
                            .map(|&id| Json::UInt(u64::from(id as u32)))
                            .collect(),
                    ),
                ),
                ("concepts_after", Json::UInt(report.concepts_after as u64)),
                ("identity_after", Json::string(identity.clone())),
                ("transcript", Json::string(report.transcript.to_hex())),
            ]);
            let mut line = row.to_compact();
            line.push('\n');
            file.write_all(line.as_bytes()).unwrap_or_else(|e| {
                eprintln!("write failed: {e}");
                std::process::exit(2);
            });
        }
        println!(
            "session {} steps {} reward {} concepts {} identity {}",
            session,
            report.steps,
            report.total_reward,
            report.concepts_after,
            report.identity_after.to_hex()
        );
        if let Some(path) = save_path {
            if let Err(e) = dianoia_host::save_mind(&mind, path) {
                eprintln!("mind save failed: {e}");
                std::process::exit(2);
            }
        }
    }
}

/// Lowercase hex of a 32-byte salt.
fn hex_salt(salt: &[u8; 32]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(64);
    for b in salt.iter() {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0xf) as usize] as char);
    }
    out
}
