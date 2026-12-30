//! The developing-mind suite: measured evidence that understanding grows
//! in every world of the crate.
//!
//! Every test here is a training run followed by a **frozen** evaluation:
//! the mind under test has learning disabled, so the number measures what
//! the mind already believes, not what it is about to learn.
//!
//! | world | test | evidence |
//! |-------|------|----------|
//! | bandit | `the_bandit_converges_on_the_lucky_arms` | frozen reward from negative to near optimal |
//! | grid | `the_grid_mind_generalizes_across_layouts` | frozen reward on unseen trap layouts |
//! | sequence | `the_sequence_mind_beats_chance` | accuracy above the 1/8 chance floor |
//! | ttt | `self_play_converges_to_the_game_value` | decisive rate 1.0 → 0.0 |
//! | all | `one_mind_holds_many_worlds` | one mind, many facets, one identity |

use dianoia_core::policy::FeatureMode;
use dianoia_core::session::{run_session, SessionConfig};
use dianoia_core::world::World;
use dianoia_core::Mind;
use dianoia_worlds::{Bandit, ChessWorld, GridWorld, Sequence, TicTacToe};

const TRAIN_CFG: SessionConfig = SessionConfig {
    max_steps: 200,
    mode: FeatureMode::Exact,
    learn: true,
};

const FROZEN_CFG: SessionConfig = SessionConfig {
    max_steps: 200,
    mode: FeatureMode::Exact,
    learn: false,
};

#[test]
fn the_bandit_converges_on_the_lucky_arms() {
    // Chance play on the 3/4-vs-1/4 bandit averages about -16; the optimal
    // locked-on-lucky-arm policy averages +32.
    let mut mind = Mind::blank(1);
    for ep in 0..40u64 {
        let mut world = Bandit::new(3);
        world.begin_episode(ep);
        let _ = run_session(&mut world, &mut mind, &TRAIN_CFG);
    }
    let mut total = 0i64;
    let mut pulls_of_lucky = 0u32;
    let mut pulls = 0u32;
    for i in 0..10u64 {
        let mut m = mind.clone();
        let mut world = Bandit::new(3);
        world.begin_episode(1_000 + i);
        let report = run_session(&mut world, &mut m, &FROZEN_CFG);
        total += report.total_reward;
        for r in &report.records {
            let [a, b] = Bandit::new(3).lucky_arms();
            if r.action as usize == a || r.action as usize == b {
                pulls_of_lucky += 1;
            }
            pulls += 1;
        }
    }
    let mean = total as f64 / 10.0;
    assert!(mean > 15.0, "mean reward {mean}");
    assert!(
        pulls_of_lucky * 100 / pulls > 80,
        "lucky pulls {pulls_of_lucky}/{pulls}"
    );
}

#[test]
fn the_grid_mind_generalizes_across_layouts() {
    // Training episodes are fresh trap layouts; the frozen evaluation runs
    // on layouts the mind has never met. The facet is keyed by the shared
    // observation semantics, so this measures transfer, not memorization.
    let mut mind = Mind::blank(1);
    for ep in 0..120u64 {
        let mut world = GridWorld::new(ep * 31 + 7);
        let _ = run_session(&mut world, &mut mind, &TRAIN_CFG);
    }
    let mut total = 0i64;
    for i in 0..16u64 {
        let mut m = mind.clone();
        let mut world = GridWorld::new(500_000 + i * 13);
        let report = run_session(&mut world, &mut m, &FROZEN_CFG);
        total += report.total_reward;
    }
    let mean = total as f64 / 16.0;
    assert!(mean > 10.0, "mean reward {mean}");
    let facet = mind
        .facet_of(&GridWorld::new(0).id())
        .expect("the grid facet exists");
    assert!(
        facet.concepts.len() > 50,
        "concepts {}",
        facet.concepts.len()
    );
}

#[test]
fn the_sequence_mind_beats_chance() {
    // Chance scores 1/8 accuracy (mean reward -96 over 128 steps); the
    // optimal context policy scores 5/8 + 3/64 (about +43).
    let mut mind = Mind::blank(2);
    for ep in 0..60u64 {
        let mut world = Sequence::new(5);
        world.begin_episode(ep);
        let _ = run_session(&mut world, &mut mind, &TRAIN_CFG);
    }
    let mut total = 0i64;
    for i in 0..10u64 {
        let mut m = mind.clone();
        let mut world = Sequence::new(5);
        world.begin_episode(1_000 + i);
        let report = run_session(&mut world, &mut m, &FROZEN_CFG);
        total += report.total_reward;
    }
    let mean_reward = total as f64 / 10.0;
    let accuracy = (mean_reward / 128.0 + 1.0) / 2.0;
    assert!(accuracy > 0.25, "accuracy {accuracy}");
}

#[test]
fn self_play_converges_to_the_game_value() {
    // One mind plays both sides. A blank mind's games are all decisive;
    // as the shared understanding improves, the game converges to its
    // value: the draw. This is the tiny-chess-agent signature — one
    // weight matrix, both sides — raised to a whole world.
    let mut mind = Mind::blank(1);
    for _ in 0..200 {
        let mut world = TicTacToe::new();
        let _ = run_session(&mut world, &mut mind, &TRAIN_CFG);
    }
    let mut decisive = 0u32;
    for _ in 0..40 {
        let mut m = mind.clone();
        let mut world = TicTacToe::new();
        let report = run_session(&mut world, &mut m, &FROZEN_CFG);
        if report.total_reward != 0 {
            decisive += 1;
        }
    }
    assert!(decisive < 8, "decisive {decisive}/40");
}

#[test]
fn chess_sessions_are_legal_and_deterministic() {
    // The chess world plays legal self-play games and replays them
    // byte-identically. Chess at v0.1 is a playable opponent, not a
    // strong one — the same honesty as the tiny chess agent.
    let run = || {
        let mut world = ChessWorld::new();
        let mut mind = Mind::blank(4);
        let report = run_session(&mut world, &mut mind, &TRAIN_CFG);
        (report.transcript, report.steps)
    };
    let (t1, s1) = run();
    let (t2, s2) = run();
    assert_eq!(t1, t2);
    assert_eq!(s1, s2);
    assert_eq!(s1, 200); // the ply cap
}

#[test]
fn one_mind_holds_many_worlds() {
    // One mind, pointed at three worlds in turn, grows three facets and
    // one identity; the knowledge of each stays namespaced.
    let mut mind = Mind::blank(8);
    let grid = GridWorld::new(1).id();
    let bandit = Bandit::new(9).id();
    let sequence = Sequence::new(4).id();
    for ep in 0..30u64 {
        let mut g = GridWorld::new(ep * 17 + 3);
        let _ = run_session(&mut g, &mut mind, &TRAIN_CFG);
        let mut b = Bandit::new(9);
        b.begin_episode(ep);
        let _ = run_session(&mut b, &mut mind, &TRAIN_CFG);
        let mut s = Sequence::new(4);
        s.begin_episode(ep);
        let _ = run_session(&mut s, &mut mind, &TRAIN_CFG);
    }
    assert_eq!(mind.facets.len(), 3);
    assert!(mind.concept_count() > 10);
    // Each facet grew on its own; identities are digest-distinct.
    assert!(mind.facet_of(&grid).is_some());
    assert!(mind.facet_of(&bandit).is_some());
    assert!(mind.facet_of(&sequence).is_some());
    // The grid facet is shared across layouts: a different layout seed is
    // the same world to the mind.
    assert_eq!(GridWorld::new(12345).id(), grid);
}
