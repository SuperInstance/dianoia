//! The world trait: everything the mind is allowed to know about a domain.
//!
//! A world speaks to the mind in exactly three moves:
//!
//! 1. `observe` — fill the world bits of the observation (bits `0..447`).
//!    What those bits mean is the world's business; the mind never learns
//!    the semantics, only the statistics.
//! 2. `action_count` / `action_tag` — how many legal actions exist right now
//!    and a stable 32-bit tag for each. A tag is how the mind recognizes an
//!    action across positions: for a grid world it is the direction, for
//!    chess it is the 16 move bits of `chess-core`.
//! 3. `act` — apply the chosen action and return the step result: a reward
//!    in `-99..=99` and whether the episode terminated.
//!
//! Nothing else exists. No feature names, no rules, no explanations. Chess,
//! a grid world, a bandit and a Markov sequence are all the same shape
//! behind this trait, which is what makes the mind domain-blind.
//!
//! # Determinism
//!
//! A world must be a deterministic function of its seed: the same seed
//! produces the same observation sequence and rewards for the same action
//! sequence. Random worlds draw their randomness from a seeded SplitMix64
//! stream inside themselves, never from the host. The world id digests the
//! name, the seed and the tuning parameters, so two differently seeded
//! worlds are two different worlds to the mind.

use plato_room_core::{Canonical, Digest};

use crate::bits::Obs;
use crate::splitmix::SplitMix64;

/// Default cap on the number of steps in one episode.
pub const WORLD_MAX_STEPS: u32 = 64;

/// The result of one applied action.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Step {
    /// Immediate reward, `-99..=99`. Only the sign drives learning.
    pub reward: i16,
    /// True when the episode is over.
    pub terminal: bool,
}

impl Step {
    /// A mid-episode step with a reward.
    pub const fn reward(reward: i16) -> Step {
        Step {
            reward,
            terminal: false,
        }
    }

    /// A terminal step with a reward.
    pub const fn terminal(reward: i16) -> Step {
        Step {
            reward,
            terminal: true,
        }
    }
}

/// A domain the mind can be pointed at.
pub trait World {
    /// Canonical identity of this world **type** — the key the mind's
    /// facet is stored under.
    ///
    /// The id must cover everything that is *semantically stable* about
    /// the world: its name, its structure seed and its tuning parameters;
    /// use [`world_id`] to build it so every world derives ids the same
    /// way. Everything that only varies between episodes (a fresh trap
    /// layout, a fresh symbol stream) must stay out of the id, so that
    /// one world's episodes all count into the one facet that knows them.
    fn id(&self) -> Digest;

    /// The world's name, one lowercase word (used in reasons and reports).
    fn name(&self) -> &str;

    /// Fill the world bits of `out` (bits `0..447`); leave the rest alone.
    fn observe(&self, out: &mut Obs);

    /// Number of legal actions right now. Zero means the episode is over.
    fn action_count(&self) -> u16;

    /// A stable 32-bit tag for action `a` (the default is `index + 1`).
    ///
    /// Tag 0 writes no action bits, so the default starts at 1 and action 0
    /// remains countable. A stable tag is how the mind's action concepts stay
    /// meaningful across positions: "move 0x0481" in chess is the same move
    /// wherever it is legal, while the index of a move inside the legal list
    /// shifts with every ply.
    fn action_tag(&self, action: u16) -> u32 {
        u32::from(action) + 1
    }

    /// Apply action `a`, returning the step result.
    fn act(&mut self, action: u16) -> Step;

    /// The episode step cap for this world.
    fn max_steps(&self) -> u32 {
        WORLD_MAX_STEPS
    }

    /// How many players this world has.
    ///
    /// `1` is an ordinary solvable world; `2` declares a zero-sum
    /// self-play world: one mind plays both sides (the house signature —
    /// both sides read the same weights) and terminal credit pays the
    /// winner and charges the loser.
    fn sides(&self) -> u8 {
        1
    }

    /// The side about to act (0-based).
    ///
    /// Single-player worlds always return 0; self-play worlds return the
    /// side currently to move. The session records each decision's
    /// eligibility under this side, so terminal credit lands on the
    /// decisions that actually made it.
    fn mover(&self) -> u8 {
        0
    }

    /// The side that just acted (0-based), for credit assignment.
    ///
    /// Single-player worlds always return 0; self-play worlds return the
    /// side whose action just moved the world.
    fn last_mover(&self) -> u8 {
        0
    }

    /// True when this world's terminal rewards are **episode outcomes** —
    /// worth crediting through the eligibility trace — rather than the last
    /// step's ordinary signal.
    ///
    /// Sparse worlds (grid episodes ending in a goal or a trap, a won or
    /// lost game) answer true: the outcome belongs to the whole episode.
    /// Worlds whose terminal reward is just the last step's own signal (the
    /// bandit's last pull, the sequence's last guess) answer false (the
    /// default): the step already counted it, and re-crediting the whole
    /// episode with one step's luck would be noise.
    fn terminal_is_outcome(&self) -> bool {
        false
    }

    /// Start a fresh episode of this world: episode `n` of the same world
    /// type, with the same identity.
    ///
    /// Worlds whose episodes differ by internal randomness re-roll it here
    /// (a fresh trap layout, a fresh symbol stream); worlds whose episodes
    /// are simply new games need nothing. The default is a no-op. Episodes
    /// are how a mind accumulates understanding of one world over many
    /// visits: every episode of one world id counts into one facet.
    fn begin_episode(&mut self, episode: u64) {
        let _ = episode;
    }
}

/// Canonical world id: `SHA-256` over the name, the seed and the tuning
/// parameters.
///
/// Every world builds its id with this helper so ids are comparable and
/// unambiguous across worlds. A world with two different seeds is two
/// worlds; the same seed and parameters always give the same id.
pub fn world_id(name: &str, seed: u64, params: &[u64]) -> Digest {
    let mut c = Canonical::new();
    c.str(name);
    c.u64(seed);
    c.u32(params.len() as u32);
    for &p in params {
        c.u64(p);
    }
    c.digest()
}

/// A seeded world RNG: SplitMix64 pre-mixed with the world seed and a
/// stream tag, so a world with several randomness streams never mixes them.
#[derive(Clone, Debug)]
pub struct WorldRng {
    inner: SplitMix64,
}

impl WorldRng {
    /// A stream named by `tag` inside world `seed`.
    pub fn new(seed: u64, tag: u64) -> WorldRng {
        let mut mix = SplitMix64::new(seed ^ tag.wrapping_mul(crate::splitmix::GOLDEN_GAMMA));
        WorldRng {
            inner: SplitMix64::new(mix.next_u64()),
        }
    }

    /// Next 64-bit value of the stream.
    pub fn next_u64(&mut self) -> u64 {
        self.inner.next_u64()
    }

    /// Next value reduced into `0..bound`.
    pub fn below(&mut self, bound: u64) -> u64 {
        self.inner.below(bound)
    }

    /// Run a coin with probability `num / den` (returns false when `den` is
    /// zero).
    pub fn coin(&mut self, num: u64, den: u64) -> bool {
        if den == 0 {
            return false;
        }
        self.next_u64() % den < num
    }
}

/// Set one-hot bit `i` of a region `base..base+n` in `out`.
///
/// A one-hot region is the cheapest honest encoding of a small categorical
/// value; worlds that want conjunctions over categories should prefer it.
pub fn one_hot(out: &mut Obs, base: usize, n: usize, i: usize) {
    if i < n {
        out.set(base + i);
    }
}

/// Record a bounded count in a one-hot bucket region `base..base+n`.
///
/// The bucket index is `count.div_ceil(bucket)` minus one, so the region is
/// one bucket per doubling: 1, 2, 3..4, 5..8, ... Counting regions like this
/// give the mind time-aware features without any arithmetic on its side.
pub fn one_hot_bucket(out: &mut Obs, base: usize, n: usize, count: u32) {
    let mut bucket = 0usize;
    let mut width = 1u32;
    while bucket < n.saturating_sub(1) && count >= width * 2 {
        width *= 2;
        bucket += 1;
    }
    if bucket < n {
        out.set(base + bucket);
    }
}

/// Sanity bound used by the worlds crate: observations must stay inside the
/// world region.
#[cfg(test)]
pub(crate) fn world_region_ok(o: &Obs) -> bool {
    o.words[7] == 0 && o.popcount() as usize <= crate::bits::WORLD_BITS
}

#[cfg(test)]
mod tests {
    use super::{one_hot, one_hot_bucket, world_id, world_region_ok, WorldRng};
    use crate::bits::Obs;

    #[test]
    fn the_region_check_admits_only_world_bits() {
        let mut o = Obs::ZERO;
        o.set(447);
        assert!(world_region_ok(&o));
        o.set(448);
        assert!(!world_region_ok(&o));
    }

    #[test]
    fn world_ids_separate_names_seeds_and_params() {
        let a = world_id("grid", 1, &[6, 5]);
        let b = world_id("grid", 2, &[6, 5]);
        let c = world_id("grid", 1, &[8, 5]);
        let d = world_id("bandit", 1, &[6, 5]);
        assert_ne!(a, b);
        assert_ne!(a, c);
        assert_ne!(a, d);
        assert_eq!(a, world_id("grid", 1, &[6, 5]));
    }

    #[test]
    fn world_rng_streams_diverge_and_repeat() {
        let mut a = WorldRng::new(5, 1);
        let mut b = WorldRng::new(5, 2);
        let first = a.next_u64();
        let other = b.next_u64();
        assert_ne!(first, other);
        let mut again = WorldRng::new(5, 1);
        assert_eq!(again.next_u64(), first);
        assert_eq!(a.next_u64(), again.next_u64());
    }

    #[test]
    fn coin_honours_its_probability() {
        let mut r = WorldRng::new(9, 3);
        let hits = (0..1000).filter(|_| r.coin(3, 10)).count();
        assert!((250..350).contains(&hits), "hits {hits}");
    }

    #[test]
    fn one_hot_regions() {
        let mut o = Obs::ZERO;
        one_hot(&mut o, 10, 4, 3);
        assert_eq!(o.popcount(), 1);
        assert!(o.get(13));
        one_hot(&mut o, 10, 4, 9);
        assert_eq!(o.popcount(), 1);
    }

    #[test]
    fn bucket_regions_double() {
        let mut o = Obs::ZERO;
        one_hot_bucket(&mut o, 0, 6, 0);
        assert!(o.get(0));
        let mut o = Obs::ZERO;
        one_hot_bucket(&mut o, 0, 6, 4);
        assert!(o.get(2));
        let mut o = Obs::ZERO;
        one_hot_bucket(&mut o, 0, 6, 1000);
        // Clamped to the last bucket.
        assert!(o.get(5));
    }
}
