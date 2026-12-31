//! Host side of the dianoia mind: argument parsing, world construction and
//! shared printing helpers for the four binaries.
//!
//! The binaries are deliberately small: they parse `--key value` arguments,
//! run the core and print what happened. No third-party crates.

#![forbid(unsafe_code)]

use dianoia_core::session::SessionReport;
use dianoia_core::Mind;
use dianoia_worlds::{Bandit, ChessWorld, GridWorld, Sequence, TicTacToe};
use std::format;
use std::io::Read;

/// Every world this host can point a mind at.
pub const WORLD_NAMES: &[&str] = &["grid", "bandit", "sequence", "ttt", "chess"];

/// A parsed `--key value` argument list.
#[derive(Clone, Debug, Default)]
pub struct Args {
    /// The raw arguments, without the program name.
    pub raw: Vec<String>,
}

impl Args {
    /// Parse the arguments that follow the program name.
    pub fn parse<I: IntoIterator<Item = String>>(it: I) -> Args {
        Args {
            raw: it.into_iter().collect(),
        }
    }

    /// The value of a flag, if present.
    ///
    /// The flag may be written with or without the leading dashes.
    pub fn get(&self, name: &str) -> Option<&str> {
        let want = name.trim_start_matches('-');
        let mut it = self.raw.iter();
        while let Some(arg) = it.next() {
            if arg.trim_start_matches('-') == want {
                return it.next().map(|s| s.as_str());
            }
        }
        None
    }

    /// The value of a flag parsed as a `u64`.
    pub fn get_u64(&self, name: &str) -> Option<u64> {
        self.get(name).and_then(|v| v.parse().ok())
    }

    /// The value of a flag parsed as a `u32`.
    pub fn get_u32(&self, name: &str) -> Option<u32> {
        self.get(name).and_then(|v| v.parse().ok())
    }

    /// True when the flag is present.
    pub fn has(&self, name: &str) -> bool {
        let want = name.trim_start_matches('-');
        self.raw.iter().any(|a| a.trim_start_matches('-') == want)
    }
}

/// Build a fresh world instance by name and world seed.
///
/// `chess` and `ttt` need no seed (one chess start position, one ttt game);
/// the seeded worlds derive everything from `wseed`.
pub fn world_by_name(name: &str, wseed: u64) -> Option<Box<dyn dianoia_core::world::World>> {
    match name {
        "grid" => Some(Box::new(GridWorld::new(wseed))),
        "bandit" => Some(Box::new(Bandit::new(wseed))),
        "sequence" => Some(Box::new(Sequence::new(wseed))),
        "ttt" => Some(Box::new(TicTacToe::new())),
        "chess" => Some(Box::new(ChessWorld::new())),
        _ => None,
    }
}

/// Load a mind from a file, or a blank one with this seed.
pub fn load_mind(path: Option<&str>, seed: u64) -> std::io::Result<Mind> {
    match path {
        Some(p) if std::path::Path::new(p).exists() => {
            let mut file = std::fs::File::open(p)?;
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes)?;
            Mind::decode(&bytes)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, format!("{e}")))
        }
        Some(_) => Ok(Mind::blank(seed)),
        None => Ok(Mind::blank(seed)),
    }
}

/// Save a mind to a file (version-3 bytes, including the candidate cache).
pub fn save_mind(mind: &Mind, path: &str) -> std::io::Result<()> {
    std::fs::write(path, mind.encode())
}

/// Facet key for a live world name.
///
/// When `name` is a closed world this host can open, the key is that
/// world's own id, so a later closed eval reads the facet the live loop
/// trained. Any other name keeps [`dianoia_core::live::live_world_id`].
pub fn live_facet_id(name: &str, seed: u64) -> dianoia_core::Digest {
    match world_by_name(name, seed) {
        Some(world) => world.id(),
        None => dianoia_core::live::live_world_id(name),
    }
}

/// Sidecar path for a live eligibility trace stored beside a mind file.
pub fn live_trace_path(mind_path: &str) -> std::string::String {
    format!("{mind_path}.live")
}

/// Load live eligibility traces from a sidecar, or start empty.
pub fn load_live_traces(mind_path: Option<&str>) -> dianoia_core::live::LiveTraces {
    let Some(path) = mind_path else {
        return dianoia_core::live::LiveTraces::new();
    };
    let sidecar = live_trace_path(path);
    match std::fs::read(&sidecar) {
        Ok(bytes) => dianoia_core::live::LiveTraces::decode(&bytes)
            .unwrap_or_else(|_| dianoia_core::live::LiveTraces::new()),
        Err(_) => dianoia_core::live::LiveTraces::new(),
    }
}

/// Save live eligibility traces beside a mind file.
pub fn save_live_traces(
    traces: &dianoia_core::live::LiveTraces,
    mind_path: &str,
) -> std::io::Result<()> {
    std::fs::write(live_trace_path(mind_path), traces.encode())
}

/// Tag used by the live CLI for action index `index`.
///
/// Tag 0 writes no action bits, so the live command uses `index + 1`.
/// `decide` and `learn` must use the same mapping.
pub fn live_cli_tag(index: u32) -> u32 {
    index.saturating_add(1)
}

/// Turn negative-concept admission on when the live caller asked for it.
///
/// The mind keeps its current setting when the flag is absent.
pub fn apply_admit_negative(mind: &mut Mind, args: &Args) {
    if args.has("admit-negative") {
        mind.config.admit_negative = true;
    }
}

/// Print one session step: tag, score, reason, commitment, and reward.
pub fn print_session_step(r: &dianoia_core::session::StepRecord) {
    println!(
        "p{:3} tag {:6} score {:7} reason \"{}\" commitment {} reward {}",
        r.step,
        format!("{:#06x}", r.tag),
        r.score,
        r.reason,
        r.commitment.to_hex(),
        r.reward
    );
}

/// Print one session: identity before, every step, then the report.
pub fn print_session(report: &SessionReport) {
    println!("identity-before {}", report.identity_before.to_hex());
    println!("mode {}", report.mode.name());
    for r in &report.records {
        print_session_step(r);
    }
    println!(
        "termination {} steps {} reward {} concepts {}->{}",
        report.termination.name(),
        report.steps,
        report.total_reward,
        report.concepts_before,
        report.concepts_after
    );
    println!("identity-after {}", report.identity_after.to_hex());
    println!("transcript {}", report.transcript.to_hex());
}

#[cfg(test)]
mod tests {
    use super::{live_cli_tag, load_mind, world_by_name, Args, WORLD_NAMES};

    #[test]
    fn flags_are_parsed() {
        let args = Args::parse(
            ["--seed", "7", "--mode", "ternary"]
                .iter()
                .map(|s| s.to_string()),
        );
        assert_eq!(args.get("seed"), Some("7"));
        assert_eq!(args.get_u64("seed"), Some(7));
        assert_eq!(args.get("mode"), Some("ternary"));
        assert!(args.get("missing").is_none());
    }

    #[test]
    fn every_advertised_world_is_buildable() {
        for &name in WORLD_NAMES {
            let w = world_by_name(name, 3).unwrap_or_else(|| panic!("no world {name}"));
            assert_eq!(w.name(), name);
        }
        assert!(world_by_name("nope", 3).is_none());
    }

    #[test]
    fn live_cli_tags_start_at_one() {
        assert_eq!(live_cli_tag(0), 1);
        assert_eq!(live_cli_tag(1), 2);
        assert_ne!(live_cli_tag(0), 0);
    }

    #[test]
    fn a_closed_world_live_key_matches_the_eval_key() {
        let grid = world_by_name("grid", 1).unwrap();
        assert_eq!(super::live_facet_id("grid", 1), grid.id());
        assert_ne!(
            super::live_facet_id("grid", 1),
            dianoia_core::live::live_world_id("grid")
        );
        let bandit = world_by_name("bandit", 1).unwrap();
        assert_eq!(super::live_facet_id("bandit", 1), bandit.id());
        assert_eq!(
            super::live_facet_id("thor-harness", 1),
            dianoia_core::live::live_world_id("thor-harness")
        );
    }

    #[test]
    fn a_missing_mind_file_starts_blank_and_garbage_fails() {
        let mind = load_mind(Some("/nonexistent/dianoia-mind"), 7).unwrap();
        assert_eq!(mind.seed, 7);
        let dir = std::env::temp_dir();
        let path = dir.join("dianoia-garbage.dmnd");
        std::fs::write(&path, b"not a mind").unwrap();
        assert!(load_mind(Some(path.to_str().unwrap()), 1).is_err());
        let _ = std::fs::remove_file(&path);
    }
}
