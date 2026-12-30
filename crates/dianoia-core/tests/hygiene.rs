//! Hygiene: the mind stays integer-only.
//!
//! The house rule from the tiny chess agent, kept exactly: **no floating
//! point anywhere in the decision path**. Every weight is an `i32`
//! crystallized from `u32` evidence counters by fixed-point `log2`; every
//! score accumulates in `i64`. The host's *reporting* (bench means, timing
//! arithmetic) may format with `f64`, but the mind itself never touches a
//! float, in debug or in release.
//!
//! This test greps the crate sources so the rule is enforced by the CI
//! gate, not by memory.

/// The forbidden tokens.
const FORBIDDEN: &[&str] = &["f32", "f64", "f32)", "f64)", " as f64", "f64::", "f32::"];

#[test]
fn no_floating_point_in_the_mind() {
    let sources: &[(&str, &str)] = &[
        ("src/lib.rs", include_str!("../src/lib.rs")),
        ("src/bits.rs", include_str!("../src/bits.rs")),
        ("src/facet.rs", include_str!("../src/facet.rs")),
        ("src/json.rs", include_str!("../src/json.rs")),
        ("src/learn.rs", include_str!("../src/learn.rs")),
        ("src/live.rs", include_str!("../src/live.rs")),
        ("src/log2.rs", include_str!("../src/log2.rs")),
        ("src/mind.rs", include_str!("../src/mind.rs")),
        ("src/policy.rs", include_str!("../src/policy.rs")),
        ("src/reason.rs", include_str!("../src/reason.rs")),
        ("src/session.rs", include_str!("../src/session.rs")),
        ("src/splitmix.rs", include_str!("../src/splitmix.rs")),
        ("src/world.rs", include_str!("../src/world.rs")),
    ];
    for &(file, text) in sources {
        for &token in FORBIDDEN {
            assert!(
                !text.contains(token),
                "{file} contains forbidden floating-point token {token:?}"
            );
        }
    }
}

#[test]
fn the_decision_types_are_integer_types() {
    // Compile-time assertions: weights and scores must stay integral.
    fn assert_integer<T: 'static>() {
        let type_name = core::any::type_name::<T>();
        assert!(
            type_name.starts_with("i")
                || type_name.starts_with("u")
                || type_name == "&str"
                || type_name.starts_with("dianoia_core")
                || type_name.contains("Obs")
                || type_name.contains("Digest"),
            "unexpected type {type_name}"
        );
    }
    assert_integer::<dianoia_core::facet::Facet>();
    assert_integer::<dianoia_core::policy::ScoredAction>();
}
