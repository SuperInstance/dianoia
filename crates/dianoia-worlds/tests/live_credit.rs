//! Live delayed credit and closed-world facet keys.

use dianoia_core::bits::Obs;
use dianoia_core::live::{decide_recording, learn_on, learn_terminal, LiveTraces};
use dianoia_core::policy::FeatureMode;
use dianoia_core::session::{run_session, SessionConfig};
use dianoia_core::world::World;
use dianoia_core::Mind;
use dianoia_worlds::{Bandit, GridWorld};

const FROZEN: SessionConfig = SessionConfig {
    max_steps: 200,
    mode: FeatureMode::Exact,
    learn: false,
};

fn observe_world(world: &dyn World) -> Obs {
    let mut obs = Obs::ZERO;
    world.observe(&mut obs);
    obs.clear_action();
    obs
}

fn tags_of(world: &dyn World) -> Vec<u32> {
    (0..world.action_count())
        .map(|a| world.action_tag(a))
        .collect()
}

fn frozen_grid_sum(mind: &Mind) -> i64 {
    let mut total = 0i64;
    for i in 0..8u64 {
        let mut probe = mind.clone();
        let mut world = GridWorld::new(1 + 1_000_000 + i * 13);
        world.begin_episode(100_000 + i);
        let report = run_session(&mut world, &mut probe, &FROZEN);
        total += report.total_reward;
    }
    total
}

#[test]
fn a_sparse_live_grid_credits_the_terminal_reward() {
    let mut mind = Mind::blank(1);
    let facet = GridWorld::new(1).id();
    for session in 0..30u64 {
        let mut traces = LiveTraces::new();
        let mut world = GridWorld::new(1);
        world.begin_episode(session);
        let mut step = 0u64;
        while world.action_count() > 0 && step < 24 {
            let obs = observe_world(&world);
            let tags = tags_of(&world);
            let (action, _) =
                decide_recording(&mut mind, &mut traces, facet, "grid", &obs, &tags, step)
                    .expect("grid action");
            let result = world.act(action);
            if result.terminal {
                learn_on(
                    &mut mind,
                    facet,
                    "grid",
                    &obs,
                    tags[action as usize],
                    tags.len() as u16,
                    result.reward,
                );
                learn_terminal(&mut mind, &mut traces, facet, "grid", result.reward);
            } else {
                learn_on(
                    &mut mind,
                    facet,
                    "grid",
                    &obs,
                    tags[action as usize],
                    tags.len() as u16,
                    0,
                );
            }
            step += 1;
        }
    }
    let trained = mind.facet_of(&facet).expect("live grid facet");
    assert!(trained.steps > 0);
    let closed = GridWorld::new(1);
    assert_eq!(closed.id(), facet);
    let sum = frozen_grid_sum(&mind);
    // The closed eval must read the facet the live loop trained.
    assert!(
        mind.facet_of(&closed.id()).is_some(),
        "closed eval missed the live facet, sum {sum}"
    );
    assert!(trained.pos_total > 0 || trained.neg_total > 0);
}

#[test]
fn a_dense_live_bandit_still_prefers_the_lucky_arms() {
    let mut mind = Mind::blank(1);
    let world_id = Bandit::new(1).id();
    for session in 0..20u64 {
        let mut traces = LiveTraces::new();
        let mut world = Bandit::new(1);
        world.begin_episode(session);
        let mut step = 0u64;
        while world.action_count() > 0 {
            let obs = observe_world(&world);
            let tags = tags_of(&world);
            let (action, _) = decide_recording(
                &mut mind,
                &mut traces,
                world_id,
                "bandit",
                &obs,
                &tags,
                step,
            )
            .expect("bandit action");
            let result = world.act(action);
            learn_on(
                &mut mind,
                world_id,
                "bandit",
                &obs,
                tags[action as usize],
                tags.len() as u16,
                result.reward,
            );
            step += 1;
        }
    }
    let lucky = Bandit::new(1).lucky_arms();
    let mut lucky_pulls = 0u32;
    let mut pulls = 0u32;
    for i in 0..8u64 {
        let mut probe = mind.clone();
        let mut world = Bandit::new(1);
        world.begin_episode(100_000 + i);
        let report = run_session(&mut world, &mut probe, &FROZEN);
        for record in &report.records {
            pulls += 1;
            if record.action as usize == lucky[0] || record.action as usize == lucky[1] {
                lucky_pulls += 1;
            }
        }
    }
    assert!(
        lucky_pulls * 100 / pulls.max(1) > 60,
        "lucky pulls {lucky_pulls}/{pulls}"
    );
}
