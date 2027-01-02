//! The plug-and-play command.
//!
//! ```text
//! dianoia demo [--world bandit] [--sessions N] [--evals N] [--seed N] [--save PATH] [GROWTH]
//! dianoia session --world grid [--seed N] [--mind PATH] [--save PATH] [--frozen]
//! dianoia live decide|learn ... [--admit-negative]
//! dianoia census --mind PATH
//! dianoia worlds
//! ```
//!
//! Every successful command prints `key value` lines. A failure prints one
//! line to stderr and exits 2.

use dianoia::demo::{run_demo, DemoConfig, WORLD_NAMES};
use dianoia_core::bits::{Obs, WORLD_BITS};
use dianoia_core::live::{decide_recording, learn_on, learn_terminal};
use dianoia_core::policy::FeatureMode;
use dianoia_core::reason::{census_bit_line, census_line};
use dianoia_core::session::{run_session, SessionConfig};
use dianoia_core::{Mind, MindConfig};
use dianoia_host::{
    apply_admit_negative, live_cli_tag, live_facet_id, load_live_traces, load_mind,
    print_session_step, save_live_traces, save_mind, world_by_name, Args,
};

fn main() {
    let mut args = std::env::args().skip(1);
    let cmd = args.next().unwrap_or_else(|| "help".into());
    let rest = Args::parse(args);
    let code = match cmd.as_str() {
        "demo" => cmd_demo(&rest),
        "session" => cmd_session(&rest),
        "live" => cmd_live(&rest),
        "census" => cmd_census(&rest),
        "worlds" => {
            for name in WORLD_NAMES {
                println!("world {name}");
            }
            0
        }
        "help" | "--help" | "-h" => {
            print_help();
            0
        }
        other => {
            eprintln!("unknown command {other:?}");
            print_help();
            2
        }
    };
    std::process::exit(code);
}

fn print_help() {
    println!("dianoia demo [--world bandit] [--sessions N] [--evals N] [--seed N] [--save PATH] [GROWTH]");
    println!("  GROWTH: --candidate-slots N  --concept-budget N  --min-support N  --mi-abs N  --mi-density N  --admit-negative");
    println!("dianoia session --world grid [--seed N] [--steps N] [--mind PATH] [--save PATH] [--frozen]");
    println!("dianoia live decide --world NAME --bits 1,4 --actions N [--mind PATH] [--step N] [--seed N] [--admit-negative]");
    println!(
        "dianoia live learn --world NAME --bits 1,4 --action I --actions N --reward R --mind PATH [--terminal] [--admit-negative]"
    );
    println!("dianoia census --mind PATH [--bits N] [--concepts N]");
    println!("dianoia worlds");
}

/// Read the growth settings. A value that does not parse is an error, never a silent default.
fn mind_settings(args: &Args, mind: &mut MindConfig) -> Result<(), String> {
    fn read<T: std::str::FromStr>(args: &Args, name: &str, into: &mut T) -> Result<(), String> {
        if args.has(name) {
            *into = args
                .get(name)
                .and_then(|v| v.parse().ok())
                .ok_or_else(|| format!("--{name} needs a whole number"))?;
        }
        Ok(())
    }
    read(args, "candidate-slots", &mut mind.candidate_slots)?;
    read(args, "concept-budget", &mut mind.concept_budget)?;
    read(args, "min-support", &mut mind.min_support)?;
    read(args, "mi-abs", &mut mind.mi_abs)?;
    read(args, "mi-density", &mut mind.mi_density)?;
    mind.admit_negative |= args.has("admit-negative");
    Ok(())
}

fn cmd_demo(args: &Args) -> i32 {
    let world = args.get("world").unwrap_or("bandit");
    let mut cfg = DemoConfig::for_world(world);
    if let Some(seed) = args.get_u64("seed") {
        cfg.seed = seed;
    }
    if let Some(sessions) = args.get_u32("sessions") {
        cfg.sessions = sessions;
    }
    if let Some(evals) = args.get_u32("evals") {
        cfg.evals = evals;
    }
    if let Err(e) = mind_settings(args, &mut cfg.mind) {
        eprintln!("{e}");
        return 2;
    }
    match run_demo(&cfg) {
        Ok(report) => {
            for line in report.lines() {
                println!("{line}");
            }
            if let Some(path) = args.get("save") {
                if let Err(e) = save_mind(&report.mind, path) {
                    eprintln!("mind save failed: {e}");
                    return 2;
                }
                println!("saved {path}");
            }
            0
        }
        Err(e) => {
            eprintln!("{e}");
            2
        }
    }
}

fn cmd_session(args: &Args) -> i32 {
    let world_name = args.get("world").unwrap_or("grid");
    let seed = args.get_u64("seed").unwrap_or(1);
    let wseed = args.get_u64("wseed").unwrap_or(seed);
    let mode = args
        .get("mode")
        .and_then(FeatureMode::from_name)
        .unwrap_or(FeatureMode::Exact);
    let max_steps = args
        .get_u32("steps")
        .unwrap_or(dianoia_core::session::DEFAULT_MAX_STEPS);
    let mut world = match world_by_name(world_name, wseed) {
        Some(w) => w,
        None => {
            eprintln!(
                "unknown world {world_name:?}; known: {}",
                WORLD_NAMES.join(", ")
            );
            return 2;
        }
    };
    let episode = args.get_u64("episode").unwrap_or(0);
    world.begin_episode(episode);
    let mut mind = match load_mind(args.get("mind"), seed) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("mind load failed: {e}");
            return 2;
        }
    };
    let cfg = SessionConfig {
        max_steps,
        mode,
        learn: !args.has("frozen"),
    };
    let report = run_session(world.as_mut(), &mut mind, &cfg);
    println!("world {world_name}");
    println!("steps {}", report.steps);
    println!("reward {}", report.total_reward);
    println!("termination {}", report.termination.name());
    println!("identity-before {}", report.identity_before.to_hex());
    println!("identity-after {}", report.identity_after.to_hex());
    println!("concepts {}", report.concepts_after);
    for step in &report.records {
        print_session_step(step);
    }
    if let Some(path) = args.get("save") {
        if let Err(e) = save_mind(&mind, path) {
            eprintln!("mind save failed: {e}");
            return 2;
        }
        println!("saved {path}");
    }
    0
}

fn cmd_live(args: &Args) -> i32 {
    let action = args.raw.first().map(|s| s.as_str()).unwrap_or("");
    let world = args.get("world").unwrap_or("live");
    let seed = args.get_u64("seed").unwrap_or(1);
    let mind_path = args.get("mind");
    let mut mind = match load_mind(mind_path, seed) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("mind load failed: {e}");
            return 2;
        }
    };
    let obs = parse_bits(args.get("bits").unwrap_or(""));
    apply_admit_negative(&mut mind, args);
    let facet = live_facet_id(world, seed);
    let mut traces = load_live_traces(mind_path);
    match action {
        "decide" => {
            let actions = args.get_u32("actions").unwrap_or(0) as u16;
            let step = args.get_u64("step").unwrap_or(mind.step_count());
            let tags: Vec<u32> = (0..u32::from(actions)).map(live_cli_tag).collect();
            match decide_recording(&mut mind, &mut traces, facet, world, &obs, &tags, step) {
                Some((choice, score)) => {
                    if let Some(path) = mind_path {
                        if let Err(e) = save_live_traces(&traces, path) {
                            eprintln!("trace save failed: {e}");
                            return 2;
                        }
                    }
                    println!("action {choice}");
                    println!("score {score}");
                    println!("steps {}", mind.step_count());
                    println!("concepts {}", mind.concept_count());
                    println!("identity {}", mind.identity_hex());
                    0
                }
                None => {
                    eprintln!("no legal action");
                    2
                }
            }
        }
        "learn" => {
            let choice = args.get_u32("action").unwrap_or(0);
            let actions = args.get_u32("actions").unwrap_or(0) as u16;
            let reward = args
                .get("reward")
                .and_then(|s| s.parse::<i16>().ok())
                .unwrap_or(0);
            if actions == 0 || choice >= u32::from(actions) {
                eprintln!("action out of range");
                return 2;
            }
            learn_on(
                &mut mind,
                facet,
                world,
                &obs,
                live_cli_tag(choice),
                actions,
                reward,
            );
            if args.has("terminal") {
                learn_terminal(&mut mind, &mut traces, facet, world, reward);
            }
            let save = args.get("save").or(mind_path);
            if let Some(path) = save {
                if let Err(e) = save_mind(&mind, path) {
                    eprintln!("mind save failed: {e}");
                    return 2;
                }
                if let Err(e) = save_live_traces(&traces, path) {
                    eprintln!("trace save failed: {e}");
                    return 2;
                }
                println!("saved {path}");
            }
            println!("identity {}", mind.identity_hex());
            println!("steps {}", mind.step_count());
            println!("concepts {}", mind.concept_count());
            0
        }
        _ => {
            eprintln!("usage: dianoia live decide|learn ...");
            2
        }
    }
}

fn cmd_census(args: &Args) -> i32 {
    let path = match args.get("mind") {
        Some(p) => p,
        None => {
            eprintln!("usage: dianoia census --mind PATH");
            return 2;
        }
    };
    let bits = args.get_u32("bits").unwrap_or(8) as usize;
    let concepts = args.get_u32("concepts").unwrap_or(8) as usize;
    let mind = match load_mind(Some(path), 0) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("mind load failed: {e}");
            return 2;
        }
    };
    // A missing path loads a blank mind in the host helper. Census needs the file.
    if !std::path::Path::new(path).exists() {
        eprintln!("mind file missing: {path}");
        return 2;
    }
    println!("identity {}", mind.identity_hex());
    println!("seed {}", mind.seed);
    println!("facets {}", mind.facets.len());
    println!("concepts {}", mind.concept_count());
    println!("steps {}", mind.step_count());
    for facet in &mind.facets {
        println!("facet {}", facet.name);
        println!("facet-steps {}", facet.steps);
        println!("outcomes {}-{}", facet.pos_total, facet.neg_total);
        let mut ranked: Vec<usize> = (0..dianoia_core::OBS_BITS).collect();
        ranked.sort_by(|&a, &b| {
            facet.bit_w[b]
                .abs()
                .cmp(&facet.bit_w[a].abs())
                .then(a.cmp(&b))
        });
        for bit in ranked
            .into_iter()
            .filter(|&b| facet.bit_w[b] != 0)
            .take(bits)
        {
            println!("bit {}", census_bit_line(bit, facet));
        }
        for (id, concept) in facet.concepts.iter().take(concepts).enumerate() {
            println!("concept {}", census_line(id, concept));
        }
    }
    0
}

fn parse_bits(text: &str) -> Obs {
    let mut obs = Obs::ZERO;
    for part in text.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        if let Ok(bit) = part.parse::<usize>() {
            if bit < WORLD_BITS {
                obs.set(bit);
            }
        }
    }
    obs
}

// Mind is constructed through load_mind.
#[allow(dead_code)]
fn _blank() -> Mind {
    Mind::blank(1)
}
