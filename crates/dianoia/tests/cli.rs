//! Command checks for the plug-and-play `dianoia` binary.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn dianoia() -> Command {
    Command::new(env!("CARGO_BIN_EXE_dianoia"))
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join("dianoia-cli-tests");
    fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

fn run(args: &[&str]) -> String {
    let output = dianoia().args(args).output().expect("dianoia");
    assert!(
        output.status.success(),
        "dianoia {:?} failed: {}",
        args,
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("utf8")
}

fn key_value<'a>(stdout: &'a str, key: &str) -> &'a str {
    stdout
        .lines()
        .find_map(|line| line.strip_prefix(&format!("{key} ")))
        .unwrap_or_else(|| panic!("missing {key} in:\n{stdout}"))
}

#[test]
fn live_action_zero_can_be_preferred_after_positive_learns() {
    let mind = scratch("action0.dmnd");
    let _ = fs::remove_file(&mind);
    let mind_s = mind.to_str().unwrap();
    for _ in 0..24 {
        run(&[
            "live",
            "learn",
            "--world",
            "tagcheck",
            "--bits",
            "3",
            "--action",
            "0",
            "--actions",
            "2",
            "--reward",
            "8",
            "--mind",
            mind_s,
        ]);
    }
    let decide = run(&[
        "live",
        "decide",
        "--world",
        "tagcheck",
        "--bits",
        "3",
        "--actions",
        "2",
        "--mind",
        mind_s,
        "--step",
        "100",
    ]);
    assert_eq!(key_value(&decide, "action"), "0", "{decide}");

    let census = run(&["census", "--mind", mind_s]);
    assert!(
        census.lines().any(|line| line.starts_with("bit a0 ")),
        "action 0 should write a distinct action bit:\n{census}"
    );
}

#[test]
fn live_learn_keeps_admit_negative_off_unless_asked() {
    let mind = scratch("admit-off.dmnd");
    let _ = fs::remove_file(&mind);
    let mind_s = mind.to_str().unwrap();
    run(&[
        "live",
        "learn",
        "--world",
        "admitcheck",
        "--bits",
        "3",
        "--action",
        "1",
        "--actions",
        "2",
        "--reward",
        "8",
        "--mind",
        mind_s,
    ]);
    let bytes = fs::read(&mind).unwrap();
    let loaded = dianoia::Mind::decode(&bytes).expect("mind");
    assert!(!loaded.config.admit_negative);

    run(&[
        "live",
        "learn",
        "--world",
        "admitcheck",
        "--bits",
        "3",
        "--action",
        "1",
        "--actions",
        "2",
        "--reward",
        "8",
        "--mind",
        mind_s,
        "--admit-negative",
    ]);
    let bytes = fs::read(&mind).unwrap();
    let loaded = dianoia::Mind::decode(&bytes).expect("mind");
    assert!(loaded.config.admit_negative);
}

#[test]
fn session_prints_reason_and_commitment_lines() {
    let stdout = run(&[
        "session", "--world", "bandit", "--seed", "1", "--steps", "2",
    ]);
    let reasons: Vec<&str> = stdout
        .lines()
        .filter(|line| line.contains(" reason \"") && line.contains(" commitment "))
        .collect();
    assert_eq!(reasons.len(), 2, "{stdout}");
    for line in reasons {
        let reason = line
            .split(" reason \"")
            .nth(1)
            .and_then(|rest| rest.split('"').next())
            .expect("reason text");
        assert!(dianoia_core_parse(reason), "reason did not parse: {reason}");
    }
}

fn dianoia_core_parse(reason: &str) -> bool {
    dianoia::dianoia_core::parse_reason(reason).is_some()
}

#[test]
fn chess_demo_prints_outcomes_beside_the_identity() {
    let stdout = run(&["demo", "--world", "chess"]);
    assert_eq!(key_value(&stdout, "outcomes"), "0-0", "{stdout}");
    assert_eq!(key_value(&stdout, "concepts"), "0", "{stdout}");
    assert_ne!(
        key_value(&stdout, "identity-before"),
        key_value(&stdout, "identity-after")
    );
    assert_eq!(key_value(&stdout, "trained-reward-sum"), "0", "{stdout}");
}

#[test]
fn every_growth_setting_reaches_the_demo_mind() {
    let base = [
        "demo",
        "--world",
        "sequence",
        "--sessions",
        "6",
        "--evals",
        "2",
    ];
    let demo = |extra: &[&str]| dianoia().args(base).args(extra).output().expect("dianoia");
    let text = |extra: &[&str]| String::from_utf8(demo(extra).stdout).unwrap();
    let plain = run(&base);
    let settings = [
        ("--candidate-slots", "512", "4096"),
        ("--concept-budget", "512", "3"),
        ("--min-support", "24", "8"),
        ("--mi-abs", "128", "100000"),
        ("--mi-density", "20", "1"),
    ];
    for (flag, default, other) in settings {
        assert_eq!(text(&[flag, default]), plain, "{flag}");
        assert_ne!(text(&[flag, other]), plain, "{flag}");
        for bad in [&[flag, "many"][..], &[flag]] {
            let out = demo(bad);
            assert!(!out.status.success(), "{bad:?}");
            assert!(
                String::from_utf8_lossy(&out.stderr).contains(flag),
                "{bad:?}"
            );
        }
    }
    assert_ne!(text(&["--admit-negative"]), plain);
    for bad in ["0", "65537"] {
        let out = demo(&["--candidate-slots", bad]);
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("1 to 65536"),
            "{bad}"
        );
    }
}
