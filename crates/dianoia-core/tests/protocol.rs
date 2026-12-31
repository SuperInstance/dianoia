//! Protocol tests over an inline world: determinism with pinned digests,
//! frozen identities, commitment format against `plato-room-core` itself,
//! reason grammar closure over real sessions, the two decision heads, and
//! mind-file continuity (save, reload, continue == uninterrupted).

use dianoia_core::bits::Obs;
use dianoia_core::policy::FeatureMode;
use dianoia_core::reason::parse_reason;
use dianoia_core::session::{run_session, SessionConfig};
use dianoia_core::world::{world_id, Step, World};
use dianoia_core::{Mind, SplitMix64};
use plato_room_core::{Commitment, Digest};

/// A tiny world with an exploitable structure: action 0 pays +1 with
/// probability 3/4, action 1 pays -1 with probability 3/4. Its episodes
/// differ by pull-stream seed; its structure (the id) never moves.
struct Biased {
    pulls: u32,
    episode: u64,
}

impl Biased {
    fn new() -> Biased {
        Biased {
            pulls: 0,
            episode: 0,
        }
    }
}

impl World for Biased {
    fn id(&self) -> Digest {
        world_id("biased", 1, &[2, 64])
    }
    fn name(&self) -> &str {
        "biased"
    }
    fn observe(&self, _out: &mut Obs) {}
    fn action_count(&self) -> u16 {
        if self.pulls >= 64 {
            0
        } else {
            2
        }
    }
    fn act(&mut self, action: u16) -> Step {
        // Deterministic pseudo-luck: a SplitMix stream keyed by the episode
        // and the pull count.
        self.pulls += 1;
        let mut rng = SplitMix64::new(self.episode ^ u64::from(self.pulls));
        let lucky = rng.next_u64() % 4 < 3;
        let good = action == 0;
        let win = if good { lucky } else { !lucky };
        let reward = if win { 1 } else { -1 };
        if self.pulls >= 64 {
            Step::terminal(reward)
        } else {
            Step::reward(reward)
        }
    }
    fn max_steps(&self) -> u32 {
        64
    }
    fn begin_episode(&mut self, episode: u64) {
        self.pulls = 0;
        self.episode = episode;
    }
}

fn cfg(learn: bool, mode: FeatureMode) -> SessionConfig {
    SessionConfig {
        max_steps: 64,
        mode,
        learn,
    }
}

#[test]
fn the_same_seed_replays_the_same_mind() {
    let run = || {
        let mut world = Biased::new();
        let mut mind = Mind::blank(11);
        let report = run_session(&mut world, &mut mind, &cfg(true, FeatureMode::Exact));
        (report.transcript, mind.identity_digest(), report.steps)
    };
    let (t1, i1, s1) = run();
    let (t2, i2, s2) = run();
    assert_eq!(t1, t2);
    assert_eq!(i1, i2);
    assert_eq!(s1, s2);
}

#[test]
fn the_pinned_digest_is_stable() {
    // The identity of the mind that lived 40 episodes of the biased world,
    // pinned so any drift in the growth engine is a failing test.
    let mut mind = Mind::blank(11);
    for i in 0..40u64 {
        let mut world = Biased::new();
        world.begin_episode(i);
        let _ = run_session(&mut world, &mut mind, &cfg(true, FeatureMode::Exact));
    }
    let hex = mind.identity_hex();
    assert_eq!(
        hex,
        "c9425891bd5e295a01cfb39d73aa1760a3d94b9c3a4d2ac14e750d366de5fa98"
    );
}

#[test]
fn a_frozen_session_moves_no_counters() {
    let mut world = Biased::new();
    let mut mind = Mind::blank(3);
    let _ = run_session(&mut world, &mut mind, &cfg(true, FeatureMode::Exact));
    let frozen = mind.identity_digest();
    let before_steps = mind.step_count();
    let mut world = Biased::new();
    let report = run_session(&mut world, &mut mind, &cfg(false, FeatureMode::Exact));
    assert_eq!(report.identity_before, report.identity_after);
    assert_eq!(report.identity_after, frozen);
    assert_eq!(mind.step_count(), before_steps);
}

#[test]
fn commitments_match_the_room_format() {
    let mut world = Biased::new();
    let mut mind = Mind::blank(5);
    let report = run_session(&mut world, &mut mind, &cfg(true, FeatureMode::Exact));
    assert!(!report.records.is_empty());
    for r in &report.records {
        // The published digest is exactly SHA-256(salt || reason), checked
        // against plato-room-core's own Commitment primitive.
        let published = Commitment::digest_of(&r.salt, &r.reason);
        assert_eq!(published, r.commitment);
        // And the record's reason parses back through the closed grammar.
        let parsed = parse_reason(&r.reason).unwrap_or_else(|| panic!("{}", r.reason));
        assert_eq!(parsed.render(), r.reason);
    }
}

#[test]
fn a_mind_file_continues_its_growth_exactly() {
    // Living 20 + 20 episodes with a save/load in between must be the
    // same mind as living 40 episodes straight through. This biased world
    // held 0 candidate slots at the save; the sequence-world continuity
    // test covers a save while candidates are still counting.
    let straight = {
        let mut mind = Mind::blank(9);
        for i in 0..40u64 {
            let mut world = Biased::new();
            world.begin_episode(i);
            let _ = run_session(&mut world, &mut mind, &cfg(true, FeatureMode::Exact));
        }
        mind.identity_digest()
    };
    let resumed = {
        let mut mind = Mind::blank(9);
        for i in 0..20u64 {
            let mut world = Biased::new();
            world.begin_episode(i);
            let _ = run_session(&mut world, &mut mind, &cfg(true, FeatureMode::Exact));
        }
        let bytes = mind.encode();
        let mut reloaded = Mind::decode(&bytes).expect("decode");
        for i in 20..40u64 {
            let mut world = Biased::new();
            world.begin_episode(i);
            let _ = run_session(&mut world, &mut reloaded, &cfg(true, FeatureMode::Exact));
        }
        reloaded.identity_digest()
    };
    assert_eq!(straight, resumed);
}

#[test]
fn every_decision_carries_a_reason_and_a_commitment() {
    let mut world = Biased::new();
    let mut mind = Mind::blank(1);
    let report = run_session(&mut world, &mut mind, &cfg(true, FeatureMode::Exact));
    for r in &report.records {
        assert!(!r.reason.is_empty());
        assert_eq!(r.commitment.to_hex().len(), 64);
        assert!(r.reason.starts_with("biased p"));
    }
}

#[test]
fn corrupted_mind_files_are_rejected() {
    let mind = Mind::blank(2);
    let bytes = mind.encode();
    assert!(Mind::decode(&bytes).is_ok());
    // A corrupted magic must break the decode.
    let mut bad_magic = bytes.clone();
    bad_magic[5] ^= 0xff;
    assert!(Mind::decode(&bad_magic).is_err());
    // Truncated bytes must break the decode.
    assert!(Mind::decode(&bytes[..bytes.len() - 1]).is_err());
    // Trailing garbage must break the decode.
    let mut stretched = bytes.clone();
    stretched.push(0);
    assert!(Mind::decode(&stretched).is_err());
}
