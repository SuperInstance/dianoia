//! Mind-file continuity on the sequence world, where candidates are still
//! counting at a save. The biased-world protocol test held 0 candidates at
//! the save, so it never checked the cache.

use dianoia_core::policy::FeatureMode;
use dianoia_core::session::{run_session, SessionConfig};
use dianoia_core::world::World;
use dianoia_core::Mind;
use dianoia_worlds::Sequence;

const TRAIN: SessionConfig = SessionConfig {
    max_steps: 200,
    mode: FeatureMode::Exact,
    learn: true,
};

const FROZEN: SessionConfig = SessionConfig {
    max_steps: 200,
    mode: FeatureMode::Exact,
    learn: false,
};

fn train_sessions(mind: &mut Mind, from: u64, to: u64) {
    for i in from..to {
        let mut world = Sequence::new(1);
        world.begin_episode(i);
        let _ = run_session(&mut world, mind, &TRAIN);
    }
}

fn frozen_sum(mind: &Mind) -> i64 {
    let mut total = 0i64;
    for i in 0..8u64 {
        let mut probe = mind.clone();
        let mut world = Sequence::new(1);
        world.begin_episode(100_000 + i);
        let report = run_session(&mut world, &mut probe, &FROZEN);
        total += report.total_reward;
    }
    total
}

fn candidate_slots(mind: &Mind) -> usize {
    mind.facets.iter().map(|f| f.candidate_count()).sum()
}

#[test]
fn a_sequence_mind_file_keeps_in_flight_candidates() {
    let mut mind = Mind::blank(1);
    train_sessions(&mut mind, 0, 15);
    let slots = candidate_slots(&mind);
    assert!(
        slots > 0,
        "sequence candidates should still be counting at the save, slots {slots}"
    );
    let identity = mind.identity_digest();
    let restored = Mind::decode(&mind.encode()).expect("decode");
    assert_eq!(restored.identity_digest(), identity);
    assert_eq!(candidate_slots(&restored), slots);
}

#[test]
fn a_sequence_save_every_session_matches_uninterrupted_growth() {
    let mut straight = Mind::blank(1);
    train_sessions(&mut straight, 0, 30);

    let mut resumed = Mind::blank(1);
    for session in 0..30u64 {
        train_sessions(&mut resumed, session, session + 1);
        resumed = Mind::decode(&resumed.encode()).expect("decode");
    }

    assert_eq!(straight.identity_digest(), resumed.identity_digest());
    assert_eq!(straight.concept_count(), resumed.concept_count());
    assert_eq!(frozen_sum(&straight), frozen_sum(&resumed));
    assert_eq!(candidate_slots(&straight), candidate_slots(&resumed));
}
