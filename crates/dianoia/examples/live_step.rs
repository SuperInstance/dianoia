//! One live decision, then one counted outcome.
//!
//! ```sh
//! cargo run --release -p dianoia --example live_step
//! ```

use dianoia::live::{decide, learn};
use dianoia::{Mind, Obs};

fn main() {
    let mut mind = Mind::blank(1);
    let mut obs = Obs::ZERO;
    obs.set(3);
    obs.set(6);
    let tags = [16, 32, 64, 96];
    let (action, score) = decide(&mut mind, "tutorial", &obs, &tags, 0).expect("a legal action");
    println!("action {action}");
    println!("score {score}");
    learn(&mut mind, "tutorial", &obs, tags[action as usize], 4, 8);
    println!("identity {}", mind.identity_hex());
    println!("steps {}", mind.step_count());
}
