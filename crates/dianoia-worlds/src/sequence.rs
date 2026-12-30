//! The sequence world: guess the next symbol of a seeded order-2 Markov
//! chain.
//!
//! This is the world that **cannot be solved by linear evidence alone**.
//! The action tag bits are good in some contexts and bad in others — the
//! tag of symbol `m` is the right answer in the contexts whose successor is
//! `m` and a wrong answer everywhere else — so tier-1 weights average out
//! toward zero and the only way to score above chance is a *conjunction*
//! concept: "after (a, b), take m". The world is the existence proof that
//! the concept tier matters **\[MEASURED in the workspace `RESULTS.md`\]**.
//!
//! # Structure
//!
//! Alphabet of `8` symbols; the chain is order 2: the next symbol depends
//! on the last two. For each of the `64` contexts the world draws a main
//! successor `m` and emits `m` with probability `5/8`, otherwise a
//! uniformly random symbol. The optimal policy scores
//! `5/8 + 3/8 · 1/8 = 0.671875`; a mind that discovers the right
//! conjunction per context approaches it; anything linear stays near the
//! `1/8` chance floor.
//!
//! # Observation bits
//!
//! | bits | meaning |
//! |------|---------|
//! | 0..7 | one-hot previous symbol |
//! | 8..15 | one-hot symbol before that |
//! | 16..19 | step bucket (doubling) |

use dianoia_core::bits::Obs;
use dianoia_core::world::{one_hot, one_hot_bucket, world_id, Step, World, WorldRng};
use plato_room_core::Digest;

/// Symbols in the alphabet.
pub const SYMBOLS: usize = 8;

/// Steps in one episode.
pub const STEPS: u32 = 128;

/// Probability numerator of the main successor (over [`SUCC_DEN`]).
pub const MAIN_NUM: u64 = 5;

/// Probability denominator of the successor draw.
pub const SUCC_DEN: u64 = 8;

/// The sequence world.
#[derive(Clone, Debug)]
pub struct Sequence {
    seed: u64,
    /// Main successor per context `(prev2 * SYMBOLS + prev1)`.
    table: [u8; SYMBOLS * SYMBOLS],
    /// Symbol draws of this episode.
    rng: WorldRng,
    /// Steps taken.
    steps: u32,
    /// Previous symbol (the one to guess after).
    prev: u8,
    /// Symbol before the previous one.
    prev2: u8,
    /// Whether the most recent guess matched (the reward sign).
    last_hit: bool,
}

impl Sequence {
    /// A sequence world seeded by `seed`.
    pub fn new(seed: u64) -> Sequence {
        let mut draw = WorldRng::new(seed, 11);
        let mut table = [0u8; SYMBOLS * SYMBOLS];
        for t in table.iter_mut() {
            *t = draw.below(SYMBOLS as u64) as u8;
        }
        let mut start = WorldRng::new(seed, 12);
        let prev = start.below(SYMBOLS as u64) as u8;
        let prev2 = start.below(SYMBOLS as u64) as u8;
        Sequence {
            seed,
            table,
            rng: WorldRng::new(seed, 13),
            steps: 0,
            prev,
            prev2,
            last_hit: false,
        }
    }

    /// The main successor of the context `(a, b)`, for tests and reports.
    pub fn successor_of(&self, a: u8, b: u8) -> u8 {
        self.table[usize::from(a) * SYMBOLS + usize::from(b)]
    }

    /// Whether the most recent guess matched (the reward sign), for tests.
    #[cfg(test)]
    pub(crate) fn last_guess_hit(&self) -> bool {
        self.last_hit
    }

    fn draw(&mut self) -> u8 {
        let main = self.successor_of(self.prev2, self.prev);
        if self.rng.coin(MAIN_NUM, SUCC_DEN) {
            main
        } else {
            self.rng.below(SYMBOLS as u64) as u8
        }
    }
}

impl World for Sequence {
    fn id(&self) -> Digest {
        world_id("sequence", self.seed, &[SYMBOLS as u64, STEPS as u64])
    }

    fn name(&self) -> &str {
        "sequence"
    }

    fn observe(&self, out: &mut Obs) {
        one_hot(out, 0, SYMBOLS, usize::from(self.prev));
        one_hot(out, SYMBOLS, SYMBOLS, usize::from(self.prev2));
        one_hot_bucket(out, 16, 4, self.steps);
    }

    fn action_count(&self) -> u16 {
        if self.steps >= STEPS {
            0
        } else {
            SYMBOLS as u16
        }
    }

    fn action_tag(&self, a: u16) -> u32 {
        1u32 << (a as usize % SYMBOLS)
    }

    fn act(&mut self, action: u16) -> Step {
        let guess = action as usize % SYMBOLS;
        let next = self.draw();
        self.prev2 = self.prev;
        self.prev = next;
        self.steps += 1;
        let hit = guess == usize::from(next);
        self.last_hit = hit;
        let reward = if hit { 1 } else { -1 };
        if self.steps >= STEPS {
            Step::terminal(reward)
        } else {
            Step::reward(reward)
        }
    }

    fn max_steps(&self) -> u32 {
        STEPS
    }

    fn begin_episode(&mut self, episode: u64) {
        // Same transition table, fresh symbol stream.
        let mut start = WorldRng::new(self.seed ^ (episode + 1), 12);
        self.prev = start.below(SYMBOLS as u64) as u8;
        self.prev2 = start.below(SYMBOLS as u64) as u8;
        self.rng = WorldRng::new(self.seed ^ (episode + 1), 13);
        self.steps = 0;
        self.last_hit = false;
    }
}

#[cfg(test)]
mod tests {
    use super::{Sequence, STEPS};
    use dianoia_core::bits::Obs;
    use dianoia_core::world::World;

    #[test]
    fn the_main_successor_dominates_each_context() {
        for seed in 0..8 {
            let mut w = Sequence::new(seed);
            let mut hits = 0;
            for _ in 0..2000 {
                // Play the main successor of the current context.
                let ctx_main = w.successor_of(w.prev2, w.prev);
                let _ = w.act(usize::from(ctx_main) as u16);
                if w.last_guess_hit() {
                    hits += 1;
                }
            }
            assert!(hits > 1000, "seed {seed} hits {hits}");
        }
    }

    #[test]
    fn observations_stay_in_the_world_region() {
        let mut w = Sequence::new(2);
        let mut o = Obs::ZERO;
        for _ in 0..16 {
            w.observe(&mut o);
            assert!(crate::test_support::world_region_ok(&o));
            let _ = w.act(0);
        }
    }

    #[test]
    fn the_same_seed_replays_the_same_symbols() {
        let run = |seed| {
            let mut w = Sequence::new(seed);
            (0..STEPS).map(|_| w.act(0).reward).collect::<Vec<i16>>()
        };
        assert_eq!(run(3), run(3));
        assert_ne!(run(3), run(4));
    }

    #[test]
    fn the_episode_ends_after_the_cap() {
        let mut w = Sequence::new(5);
        for _ in 0..STEPS {
            let _ = w.act(0);
        }
        assert_eq!(w.action_count(), 0);
    }

    #[test]
    fn ids_separate_seeds() {
        assert_eq!(Sequence::new(1).id(), Sequence::new(1).id());
        assert_ne!(Sequence::new(1).id(), Sequence::new(2).id());
    }
}
