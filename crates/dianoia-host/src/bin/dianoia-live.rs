//! Decide and learn one step at a time, for a host that stays up.
//!
//! ```text
//! dianoia-live decide --mind PATH --world NAME --bits 1,4,9 --actions 4 [--step N] [--seed 1] [--admit-negative]
//! dianoia-live learn  --mind PATH --world NAME --bits 1,4,9 --action 2 --actions 4 --reward 1 --save PATH [--terminal] [--admit-negative]
//! ```
//!
//! `decide` prints `action`, `score`, and `identity`. `learn` updates the
//! mind and prints the new `identity`. `--mind` may be absent on the first
//! decide; `--save` defaults to `--mind` on learn.
//!
//! Action tags are `index + 1`. Tag 0 writes no action bits, so action 0
//! would otherwise be invisible. `--action` is still the index `decide`
//! printed. Negative-concept admission stays at the mind file's setting
//! unless `--admit-negative` is present.
//!
//! `decide` records the observation on a live eligibility sidecar beside
//! the mind file. Immediate `learn` keeps the per-step count. `learn
//! --terminal` then applies recency-weighted episode credit and clears
//! the trace. The sidecar is host state, not part of the identity.

use dianoia_core::bits::Obs;
use dianoia_core::live::{decide_recording, learn_on, learn_terminal};
use dianoia_core::Mind;
use dianoia_host::{
    apply_admit_negative, live_cli_tag, live_facet_id, load_live_traces, load_mind,
    save_live_traces, save_mind, Args,
};

fn main() {
    let mut args_iter = std::env::args().skip(1);
    let cmd = args_iter.next().unwrap_or_default();
    let args = Args::parse(args_iter);
    let world = args.get("world").unwrap_or("live");
    let seed = args.get_u64("seed").unwrap_or(1);
    let mind_path = args.get("mind");
    let mut mind = match load_mind(mind_path, seed) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("mind: {e}");
            std::process::exit(2);
        }
    };
    let obs = parse_bits(args.get("bits").unwrap_or(""));
    apply_admit_negative(&mut mind, &args);
    let facet = live_facet_id(world, seed);
    let mut traces = load_live_traces(mind_path);
    match cmd.as_str() {
        "decide" => {
            let actions = args.get_u32("actions").unwrap_or(0) as u16;
            let step = args.get_u64("step").unwrap_or(mind.step_count());
            let tags: Vec<u32> = (0..u32::from(actions)).map(live_cli_tag).collect();
            match decide_recording(&mut mind, &mut traces, facet, world, &obs, &tags, step) {
                Some((action, score)) => {
                    if let Some(path) = mind_path {
                        if let Err(e) = save_live_traces(&traces, path) {
                            eprintln!("trace: {e}");
                            std::process::exit(2);
                        }
                    }
                    println!("action {action}");
                    println!("score {score}");
                    println!("steps {}", mind.step_count());
                    println!("concepts {}", mind.concept_count());
                    println!("identity {}", mind.identity_hex());
                }
                None => {
                    eprintln!("no legal action");
                    std::process::exit(2);
                }
            }
        }
        "learn" => {
            let action = args.get_u32("action").unwrap_or(0);
            let actions = args.get_u32("actions").unwrap_or(0) as u16;
            let reward = args
                .get("reward")
                .and_then(|s| s.parse::<i16>().ok())
                .unwrap_or(0);
            if actions == 0 || action >= u32::from(actions) {
                eprintln!("action out of range");
                std::process::exit(2);
            }
            learn_on(
                &mut mind,
                facet,
                world,
                &obs,
                live_cli_tag(action),
                actions,
                reward,
            );
            if args.has("terminal") {
                learn_terminal(&mut mind, &mut traces, facet, world, reward);
            }
            let save = args.get("save").or(mind_path);
            if let Some(path) = save {
                if let Err(e) = save_mind(&mind, path) {
                    eprintln!("save: {e}");
                    std::process::exit(2);
                }
                if let Err(e) = save_live_traces(&traces, path) {
                    eprintln!("trace: {e}");
                    std::process::exit(2);
                }
            }
            println!("identity {}", mind.identity_hex());
            println!("steps {}", mind.step_count());
            println!("concepts {}", mind.concept_count());
        }
        _ => {
            eprintln!("usage: dianoia-live decide|learn ...");
            std::process::exit(2);
        }
    }
}

fn parse_bits(text: &str) -> Obs {
    let mut obs = Obs::ZERO;
    for part in text.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        if let Ok(bit) = part.parse::<usize>() {
            if bit < dianoia_core::bits::WORLD_BITS {
                obs.set(bit);
            }
        }
    }
    obs
}

// Mind is used through load_mind; keep the import honest for the blank path.
#[allow(dead_code)]
fn _blank() -> Mind {
    Mind::blank(1)
}
