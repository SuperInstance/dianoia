//! The demonstration is deterministic, and the bandit proof improves.

use dianoia::{run_demo, DemoConfig};

#[test]
fn bandit_demo_is_deterministic_and_improves() {
    let cfg = DemoConfig::bandit();
    let a = run_demo(&cfg).expect("demo");
    let b = run_demo(&cfg).expect("demo");
    assert_eq!(a.identity_after, b.identity_after);
    assert_eq!(a.trained_reward_sum, b.trained_reward_sum);
    assert_ne!(a.identity_before, a.identity_after);
    assert!(
        a.improved(),
        "baseline {} trained {}",
        a.baseline_reward_sum,
        a.trained_reward_sum
    );
}

#[test]
fn unknown_world_is_an_error() {
    let mut cfg = DemoConfig::bandit();
    cfg.world = "no-such-world".into();
    assert!(run_demo(&cfg).is_err());
}
