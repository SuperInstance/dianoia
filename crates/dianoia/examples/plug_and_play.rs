//! Train a blank mind on the bandit and print whether the score rose.
//!
//! ```sh
//! cargo run --release -p dianoia --example plug_and_play
//! ```

use dianoia::{run_demo, DemoConfig};

fn main() {
    let report = run_demo(&DemoConfig::bandit()).expect("bandit demo");
    for line in report.lines() {
        println!("{line}");
    }
}
