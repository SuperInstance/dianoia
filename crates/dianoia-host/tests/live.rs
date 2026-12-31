//! Command checks for `dianoia-live`.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn live() -> Command {
    Command::new(env!("CARGO_BIN_EXE_dianoia-live"))
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join("dianoia-live-tests");
    fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

fn run(args: &[&str]) -> String {
    let output = live().args(args).output().expect("dianoia-live");
    assert!(
        output.status.success(),
        "dianoia-live {:?} failed: {}",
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
}

#[test]
fn live_learn_keeps_admit_negative_off() {
    let mind = scratch("admit-off.dmnd");
    let _ = fs::remove_file(&mind);
    let mind_s = mind.to_str().unwrap();
    run(&[
        "learn",
        "--world",
        "admitcheck",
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
    let bytes = fs::read(&mind).unwrap();
    let loaded = dianoia_core::Mind::decode(&bytes).expect("mind");
    assert!(!loaded.config.admit_negative);
}

#[test]
fn live_terminal_flag_is_accepted() {
    let mind = scratch("terminal.dmnd");
    let _ = fs::remove_file(&mind);
    let _ = fs::remove_file(scratch("terminal.dmnd.live"));
    let mind_s = mind.to_str().unwrap();
    run(&[
        "decide",
        "--world",
        "delaycheck",
        "--bits",
        "3",
        "--actions",
        "2",
        "--mind",
        mind_s,
        "--step",
        "0",
    ]);
    let learned = run(&[
        "learn",
        "--world",
        "delaycheck",
        "--bits",
        "3",
        "--action",
        "0",
        "--actions",
        "2",
        "--reward",
        "33",
        "--mind",
        mind_s,
        "--terminal",
    ]);
    assert!(learned.contains("identity "), "{learned}");
}
