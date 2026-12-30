//! The bandit: eight arms, sixty-four pulls, two of them secretly lucky.
//!
//! A dense world: every pull pays +1 or −1 immediately, so tier-1 bit
//! statistics alone solve it — the tag bits of the lucky arms accumulate
//! positive evidence and the policy converges on them. It exists to show
//! the *linear* tier of the mind learning with no concepts at all, the
//! baseline the concept tier must beat on harder worlds.
//!
//! # Observation bits
//!
//! | bits | meaning |
//! |------|---------|
//! | 0..5 | pull bucket (doubling) |
//! | 6 | the last pull paid +1 |
//! | 7..14 | one-hot last arm |
//!
//! # The secret
//!
//! Two arms win with probability `3/4`, the other six with `1/4`; which
//! two is decided by the world seed. An untrained mind scores about `0`
//! on the ±1 rewards; a trained one converges on the lucky pair (measured
//! in the workspace `RESULTS.md`).

use dianoia_core::bits::Obs;
use dianoia_core::world::{one_hot, one_hot_bucket, world_id, Step, World, WorldRng};
use plato_room_core::Digest;

/// Arms in the bandit.
pub const ARMS: usize = 8;

/// Pulls in one episode.
pub const PULLS: u32 = 64;

/// Win probability of a lucky arm (numerator, over [`WIN_DEN`]).
pub const LUCKY_NUM: u64 = 3;

/// Win probability denominator.
pub const WIN_DEN: u64 = 4;

/// Win probability of an unlucky arm (numerator, over [`WIN_DEN`]).
pub const PLAIN_NUM: u64 = 1;

/// The eight-armed bandit.
#[derive(Clone, Debug)]
pub struct Bandit {
    seed: u64,
    /// The two lucky arms.
    lucky: [usize; 2],
    /// Draws of this episode.
    rng: WorldRng,
    /// Pulls taken.
    pulls: u32,
    /// The last arm pulled (255 = none yet).
    last_arm: u8,
    /// The last reward's sign.
    last_win: bool,
}

impl Bandit {
    /// A bandit seeded by `seed`.
    pub fn new(seed: u64) -> Bandit {
        let mut pick = WorldRng::new(seed, 7);
        let a = pick.below(ARMS as u64) as usize;
        let mut b = pick.below(ARMS as u64) as usize;
        if b == a {
            b = (b + 1) % ARMS;
        }
        Bandit {
            seed,
            lucky: [a, b],
            rng: WorldRng::new(seed, 8),
            pulls: 0,
            last_arm: u8::MAX,
            last_win: false,
        }
    }

    /// The lucky arms, for tests and reports.
    pub const fn lucky_arms(&self) -> [usize; 2] {
        self.lucky
    }

    fn win_probability(&self, arm: usize) -> (u64, u64) {
        if self.lucky.contains(&arm) {
            (LUCKY_NUM, WIN_DEN)
        } else {
            (PLAIN_NUM, WIN_DEN)
        }
    }
}

impl World for Bandit {
    fn id(&self) -> Digest {
        world_id("bandit", self.seed, &[ARMS as u64, PULLS as u64])
    }

    fn name(&self) -> &str {
        "bandit"
    }

    fn observe(&self, out: &mut Obs) {
        one_hot_bucket(out, 0, 6, self.pulls);
        if self.last_win {
            out.set(6);
        }
        if self.last_arm != u8::MAX {
            one_hot(out, 7, ARMS, usize::from(self.last_arm));
        }
    }

    fn action_count(&self) -> u16 {
        if self.pulls >= PULLS {
            0
        } else {
            ARMS as u16
        }
    }

    fn action_tag(&self, a: u16) -> u32 {
        1u32 << (a as usize % ARMS)
    }

    fn act(&mut self, action: u16) -> Step {
        let arm = action as usize % ARMS;
        let (num, den) = self.win_probability(arm);
        let win = self.rng.coin(num, den);
        self.pulls += 1;
        self.last_arm = arm as u8;
        self.last_win = win;
        let reward = if win { 1 } else { -1 };
        if self.pulls >= PULLS {
            Step::terminal(reward)
        } else {
            Step::reward(reward)
        }
    }

    fn max_steps(&self) -> u32 {
        PULLS
    }

    fn begin_episode(&mut self, episode: u64) {
        // Same lucky arms, fresh pull stream: the structure (the id) is
        // the seed, the episode is the draw.
        self.rng = WorldRng::new(self.seed ^ (episode + 1), 8);
        self.pulls = 0;
        self.last_arm = u8::MAX;
        self.last_win = false;
    }
}

#[cfg(test)]
mod tests {
    use super::{Bandit, ARMS, PULLS};
    use dianoia_core::bits::Obs;
    use dianoia_core::world::{Step, World};

    #[test]
    fn two_distinct_lucky_arms_per_seed() {
        for seed in 0..64 {
            let b = Bandit::new(seed);
            let [a, c] = b.lucky_arms();
            assert_ne!(a, c);
            assert!(a < ARMS && c < ARMS);
        }
    }

    #[test]
    fn the_lucky_arms_actually_pay_more() {
        for seed in 0..8 {
            for &lucky in Bandit::new(seed).lucky_arms().iter() {
                // One episode pulling the same arm: the win rate must sit
                // around 3/4 (64 draws of the seeded stream).
                let mut w = Bandit::new(seed);
                let mut wins = 0;
                while w.action_count() > 0 {
                    if w.act(lucky as u16).reward > 0 {
                        wins += 1;
                    }
                }
                assert!((36..60).contains(&wins), "seed {seed} arm {lucky}: {wins}");
            }
        }
    }

    #[test]
    fn observations_stay_in_the_world_region() {
        let mut w = Bandit::new(1);
        let mut o = Obs::ZERO;
        for a in 0..ARMS as u16 {
            let _ = w.act(a);
            w.observe(&mut o);
            assert!(crate::test_support::world_region_ok(&o));
        }
    }

    #[test]
    fn the_same_seed_replays_the_same_rewards() {
        let run = |seed| {
            let mut w = Bandit::new(seed);
            (0..PULLS)
                .map(|i| w.act(i as u16 % ARMS as u16).reward)
                .collect::<Vec<i16>>()
        };
        assert_eq!(run(4), run(4));
        assert_ne!(run(4), run(5));
    }

    #[test]
    fn the_episode_ends_after_sixty_four_pulls() {
        let mut w = Bandit::new(9);
        let mut last = Step::reward(0);
        for i in 0..PULLS {
            last = w.act(i as u16 % ARMS as u16);
        }
        assert!(last.terminal);
        assert_eq!(w.action_count(), 0);
    }

    #[test]
    fn ids_separate_seeds() {
        assert_eq!(Bandit::new(1).id(), Bandit::new(1).id());
        assert_ne!(Bandit::new(1).id(), Bandit::new(2).id());
    }
}
