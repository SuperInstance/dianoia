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

/// Save a mind to a file (its canonical bytes).
pub fn save_mind(mind: &Mind, path: &str) -> std::io::Result<()> {
    std::fs::write(path, mind.encode())
}

/// Print one session: identity before, every step, then the report.
pub fn print_session(report: &SessionReport) {
    println!("identity-before {}", report.identity_before.to_hex());
    println!("mode {}", report.mode.name());
    for r in &report.records {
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
    use super::{load_mind, world_by_name, Args, WORLD_NAMES};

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
