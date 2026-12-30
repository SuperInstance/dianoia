//! Decide and learn one step at a time, for a host that stays up.
//!
//! ```text
//! dianoia-live decide --mind PATH --world NAME --bits 1,4,9 --actions 4 [--step N] [--seed 1]
//! dianoia-live learn  --mind PATH --world NAME --bits 1,4,9 --action 2 --actions 4 --reward 1 --save PATH
//! ```
//!
//! `decide` prints `action`, `score`, and `identity`. `learn` updates the
//! mind and prints the new `identity`. `--mind` may be absent on the first
//! decide; `--save` defaults to `--mind` on learn.

use dianoia_core::bits::Obs;
use dianoia_core::live::{decide, learn};
use dianoia_core::Mind;
use dianoia_host::{load_mind, save_mind, Args};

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
    match cmd.as_str() {
        "decide" => {
            let actions = args.get_u32("actions").unwrap_or(0) as u16;
            let step = args.get_u64("step").unwrap_or(mind.step_count());
            let tags: Vec<u32> = (0..actions).map(u32::from).collect();
            match decide(&mut mind, world, &obs, &tags, step) {
                Some((action, score)) => {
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
            learn(&mut mind, world, &obs, action, actions, reward);
            let save = args.get("save").or(mind_path);
            if let Some(path) = save {
                if let Err(e) = save_mind(&mind, path) {
                    eprintln!("save: {e}");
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
