//! Point the mind at a world that is not one of the examples.
//!
//! Each episode is 32 calls. Bit 0 means heads, bit 1 means tails. Action 1
//! calls heads. A correct call pays +1, a wrong call pays -1. Both sides
//! have their own bit, so each correct call can become a conjunction.
//!
//! Action tags start at 1. A tag of 0 writes no action bits. The episode
//! has many steps so the tie-break can try both actions. A one-step
//! episode always decides at step 0, and a blank mind then repeats the
//! same tied choice.
//!
//! ```sh
//! cargo run --release -p dianoia --example own_world
//! ```

use dianoia::{run_session, world_id, Digest, Mind, Obs, SessionConfig, Step, World};

const CALLS: u32 = 32;

struct Coin {
    heads: bool,
    step: u32,
}

impl World for Coin {
    fn id(&self) -> Digest {
        world_id("coin", 0, &[])
    }
    fn name(&self) -> &str {
        "coin"
    }
    fn observe(&self, out: &mut Obs) {
        if self.heads {
            out.set(0);
        } else {
            out.set(1);
        }
    }
    fn action_count(&self) -> u16 {
        if self.step >= CALLS {
            0
        } else {
            2
        }
    }
    fn action_tag(&self, action: u16) -> u32 {
        u32::from(action) + 1
    }
    fn act(&mut self, action: u16) -> Step {
        let correct = (action == 1) == self.heads;
        self.step += 1;
        self.heads = !self.heads;
        let reward = if correct { 1 } else { -1 };
        if self.step >= CALLS {
            Step::terminal(reward)
        } else {
            Step::reward(reward)
        }
    }
    fn max_steps(&self) -> u32 {
        CALLS
    }
    fn begin_episode(&mut self, episode: u64) {
        self.heads = episode % 2 == 0;
        self.step = 0;
    }
}

fn frozen_reward(mind: &Mind) -> i64 {
    let cfg = SessionConfig {
        learn: false,
        ..SessionConfig::default()
    };
    let mut reward = 0i64;
    for episode in 0..8 {
        let mut world = Coin {
            heads: true,
            step: 0,
        };
        world.begin_episode(episode);
        let mut probe = mind.clone();
        reward += run_session(&mut world, &mut probe, &cfg).total_reward;
    }
    reward
}

fn main() {
    let baseline = frozen_reward(&Mind::blank(1));
    let mut mind = Mind::blank(1);
    let cfg = SessionConfig::default();
    for episode in 0..40 {
        let mut world = Coin {
            heads: true,
            step: 0,
        };
        world.begin_episode(episode);
        let _ = run_session(&mut world, &mut mind, &cfg);
    }
    println!("baseline-reward {baseline}");
    println!("trained-reward {}", frozen_reward(&mind));
    println!("concepts {}", mind.concept_count());
    println!("steps {}", mind.step_count());
    println!("identity {}", mind.identity_hex());
}
