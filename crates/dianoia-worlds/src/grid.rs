//! The grid world: a 4×4 floor, a goal in the far corner, one seeded trap,
//! four moves.
//!
//! A single-player shaped world. Each non-terminal step pays +1 when the
//! move reduces Manhattan distance to the goal, and −1 otherwise, including
//! a blocked bump into a wall. Reaching the goal pays +33 and ends the
//! episode. Stepping on the trap pays −15 and ends the episode. After 24
//! steps the episode ends with reward 0. Terminal credit still runs through
//! the eligibility trace, because this world reports terminal rewards as
//! episode outcomes.
//!
//! # Observation bits
//!
//! | bits | meaning |
//! |------|---------|
//! | 0..3 | one-hot column |
//! | 4..7 | one-hot row |
//! | 11..14 | goal is East / West / North / South |
//! | 15..18 | wall North / East / South / West |
//! | 19..22 | adjacent cell North / East / South / West is a trap |
//! | 23..28 | step bucket (doubling) |
//!
//! The direction and trap-adjacency bits are the learnable signal: the
//! conjunction "goal-is-East ∧ take-East" is exactly the concept a growing
//! mind is expected to admit, and the census report of a trained mind shows
//! it **\[MEASURED in the workspace `RESULTS.md`\]**.

use dianoia_core::bits::Obs;
use dianoia_core::world::{one_hot, one_hot_bucket, world_id, Step, World};
use plato_room_core::Digest;

/// Columns of the grid.
pub const COLS: usize = 4;

/// Rows of the grid.
pub const ROWS: usize = 4;

/// Number of traps.
pub const TRAPS: usize = 1;

/// Reward for reaching the goal.
pub const GOAL_REWARD: i16 = 33;

/// Reward for stepping on a trap.
pub const TRAP_REWARD: i16 = -15;

/// The four moves, in index order: North, East, South, West.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Move {
    /// +1 row.
    North,
    /// +1 column.
    East,
    /// -1 row.
    South,
    /// -1 column.
    West,
}

impl Move {
    /// The move of action index `a`.
    pub fn of(a: u16) -> Move {
        match a % 4 {
            0 => Move::North,
            1 => Move::East,
            2 => Move::South,
            _ => Move::West,
        }
    }

    /// The (dx, dy) offset of the move.
    pub const fn delta(self) -> (i32, i32) {
        match self {
            Move::North => (0, 1),
            Move::East => (1, 0),
            Move::South => (0, -1),
            Move::West => (-1, 0),
        }
    }
}

/// A 4×4 grid world with a goal in the far corner and one seeded trap.
#[derive(Clone, Debug)]
pub struct GridWorld {
    seed: u64,
    /// Trap cells (not the start, not the goal).
    traps: [usize; TRAPS],
    /// Agent column.
    x: usize,
    /// Agent row.
    y: usize,
    /// Steps taken.
    steps: u32,
    /// True when the episode ended.
    done: bool,
}

impl GridWorld {
    /// A grid world seeded by `seed`: the traps move, the goal stays at the
    /// far corner, the agent starts at the origin.
    pub fn new(seed: u64) -> GridWorld {
        let mut rng = dianoia_core::world::WorldRng::new(seed, 1);
        let goal = Self::goal();
        let mut traps = [0usize; TRAPS];
        let mut i = 0;
        while i < TRAPS {
            let cell = rng.below((COLS * ROWS) as u64) as usize;
            if cell != 0 && cell != goal && !traps.contains(&cell) {
                traps[i] = cell;
                i += 1;
            }
        }
        GridWorld {
            seed,
            traps,
            x: 0,
            y: 0,
            steps: 0,
            done: false,
        }
    }

    /// The goal cell, index `row * COLS + col`, always the far corner.
    pub const fn goal() -> usize {
        (ROWS - 1) * COLS + (COLS - 1)
    }

    /// The goal column.
    const fn goal_x() -> usize {
        COLS - 1
    }

    /// The goal row.
    const fn goal_y() -> usize {
        ROWS - 1
    }

    fn cell(&self) -> usize {
        self.y * COLS + self.x
    }

    fn is_trap(&self, cell: usize) -> bool {
        self.traps.contains(&cell)
    }

    /// The trap cells, for tests and reports.
    pub fn trap_cells(&self) -> [usize; TRAPS] {
        self.traps
    }
}

impl World for GridWorld {
    fn id(&self) -> Digest {
        // Layout-independent by design: the observation bits mean the same
        // thing in every trap layout, so every grid episode — whatever
        // its seed — counts into the one facet that knows "toward the
        // goal, away from the traps".
        world_id("grid", 0, &[COLS as u64, ROWS as u64, TRAPS as u64])
    }

    fn name(&self) -> &str {
        "grid"
    }

    fn observe(&self, out: &mut Obs) {
        let gx = (Self::goal() % COLS) as i32;
        let gy = (Self::goal() / COLS) as i32;
        one_hot(out, 0, COLS, self.x);
        one_hot(out, COLS, ROWS, self.y);
        if gx > self.x as i32 {
            out.set(11);
        }
        if gx < self.x as i32 {
            out.set(12);
        }
        if gy > self.y as i32 {
            out.set(13);
        }
        if gy < self.y as i32 {
            out.set(14);
        }
        // Walls: the moves that would leave the grid.
        if self.y + 1 >= ROWS {
            out.set(15); // wall North
        }
        if self.x + 1 >= COLS {
            out.set(16); // wall East
        }
        if self.y == 0 {
            out.set(17); // wall South
        }
        if self.x == 0 {
            out.set(18); // wall West
        }
        // Trap adjacency: North, East, South, West.
        let deltas = [(0, 1), (1, 0), (0, -1), (-1, 0)];
        for (i, &(dx, dy)) in deltas.iter().enumerate() {
            let nx = self.x as i32 + dx;
            let ny = self.y as i32 + dy;
            let inside = nx >= 0 && nx < COLS as i32 && ny >= 0 && ny < ROWS as i32;
            if inside && self.is_trap(ny as usize * COLS + nx as usize) {
                out.set(19 + i);
            }
        }
        one_hot_bucket(out, 23, 6, self.steps);
    }

    fn action_count(&self) -> u16 {
        if self.done {
            0
        } else {
            4
        }
    }

    fn action_tag(&self, a: u16) -> u32 {
        1u32 << (a % 4)
    }

    fn act(&mut self, action: u16) -> Step {
        if self.done {
            return Step::terminal(0);
        }
        let (dx, dy) = Move::of(action).delta();
        let nx = (self.x as i32 + dx).clamp(0, COLS as i32 - 1) as usize;
        let ny = (self.y as i32 + dy).clamp(0, ROWS as i32 - 1) as usize;
        // Shaped step reward: the world is a teacher — every step tells
        // whether it moved the agent closer to or further from the goal.
        let before = (Self::goal_x() as i32 - self.x as i32).abs()
            + (Self::goal_y() as i32 - self.y as i32).abs();
        let after =
            (Self::goal_x() as i32 - nx as i32).abs() + (Self::goal_y() as i32 - ny as i32).abs();
        let moved = nx != self.x || ny != self.y;
        self.x = nx;
        self.y = ny;
        self.steps += 1;
        let cell = self.cell();
        if cell == Self::goal() {
            self.done = true;
            Step::terminal(GOAL_REWARD)
        } else if self.is_trap(cell) {
            self.done = true;
            Step::terminal(TRAP_REWARD)
        } else if self.steps >= 24 {
            self.done = true;
            Step::terminal(0)
        } else if moved && after < before {
            Step::reward(1)
        } else {
            Step::reward(-1)
        }
    }

    fn terminal_is_outcome(&self) -> bool {
        true
    }

    fn max_steps(&self) -> u32 {
        24
    }

    fn begin_episode(&mut self, episode: u64) {
        // A fresh trap layout on the same floor: the episode seed mixes
        // into the trap stream, everything else resets.
        let mut rng = dianoia_core::world::WorldRng::new(self.seed ^ (episode + 1), 1);
        let goal = Self::goal();
        let mut traps = [0usize; TRAPS];
        let mut i = 0;
        while i < TRAPS {
            let cell = rng.below((COLS * ROWS) as u64) as usize;
            if cell != 0 && cell != goal && !traps.contains(&cell) {
                traps[i] = cell;
                i += 1;
            }
        }
        self.traps = traps;
        self.x = 0;
        self.y = 0;
        self.steps = 0;
        self.done = false;
    }
}

#[cfg(test)]
mod tests {
    use super::{GridWorld, Move, COLS, ROWS, TRAPS};
    use dianoia_core::bits::Obs;
    use dianoia_core::world::World;

    #[test]
    fn observations_stay_in_the_world_region() {
        let mut w = GridWorld::new(3);
        let mut o = Obs::ZERO;
        for _ in 0..24 {
            w.observe(&mut o);
            assert!(crate::test_support::world_region_ok(&o));
            let _ = w.act(1); // walk East until the wall
        }
    }

    #[test]
    fn the_same_seed_replays_the_same_episode() {
        let run = |seed| {
            let mut w = GridWorld::new(seed);
            let mut o = Obs::ZERO;
            let mut rewards = Vec::new();
            for a in [1u16, 1, 0, 0, 1, 1, 0, 0] {
                w.observe(&mut o);
                rewards.push(w.act(a).reward);
            }
            (o, rewards, w.trap_cells())
        };
        assert_eq!(run(5), run(5));
        assert_ne!(run(5), run(6));
    }

    #[test]
    fn the_goal_pays_when_stepped_on() {
        let mut w = GridWorld::new(1);
        assert_eq!(w.trap_cells().len(), TRAPS);
        // Stand one below the far-corner goal (tests may set private state).
        w.x = COLS - 1;
        w.y = ROWS - 2;
        let step = w.act(0); // North into the corner.
        assert!(step.terminal);
        assert_eq!(step.reward, super::GOAL_REWARD);
    }

    #[test]
    fn walls_hold_the_agent_inside() {
        let mut w = GridWorld::new(2);
        // West from the origin: stay.
        let _ = w.act(3);
        let mut o = Obs::ZERO;
        w.observe(&mut o);
        assert!(o.get(0) && o.get(COLS)); // column 0, row 0
                                          // South from the origin: stay.
        let _ = w.act(2);
        w.observe(&mut o);
        assert!(o.get(0) && o.get(COLS));
    }

    #[test]
    fn trap_cells_are_never_start_or_goal() {
        for seed in 0..64 {
            let w = GridWorld::new(seed);
            for &t in w.trap_cells().iter() {
                assert_ne!(t, 0);
                assert_ne!(t, GridWorld::goal());
            }
        }
    }

    #[test]
    fn a_random_walk_sometimes_reaches_the_goal() {
        // The world must be winnable by chance, or a blank mind can never
        // earn its first positive evidence.
        let mut rng = dianoia_core::world::WorldRng::new(0, 99);
        let mut goals = 0;
        let mut traps = 0;
        for ep in 0..400u64 {
            let mut w = GridWorld::new(ep * 31 + 7);
            loop {
                if w.action_count() == 0 {
                    break;
                }
                let a = rng.below(4) as u16;
                let s = w.act(a);
                if s.terminal {
                    if s.reward > 0 {
                        goals += 1;
                    } else if s.reward < 0 {
                        traps += 1;
                    }
                    break;
                }
            }
        }
        assert!(goals > 20, "goals {goals}");
        assert!(traps > 20, "traps {traps}");
    }

    #[test]
    fn ids_are_layout_independent() {
        // Every grid layout is one world: the facet keying is the shared
        // observation semantics, not the particular trap layout.
        assert_eq!(GridWorld::new(1).id(), GridWorld::new(1).id());
        assert_eq!(GridWorld::new(1).id(), GridWorld::new(2).id());
    }

    #[test]
    fn episodes_re_roll_the_layout_on_the_same_floor() {
        let mut w = GridWorld::new(4);
        let first = w.trap_cells();
        w.begin_episode(1);
        let second = w.trap_cells();
        // Fresh traps, same world identity, agent back at the origin.
        assert_ne!(first, second);
        assert_eq!(w.id(), GridWorld::new(4).id());
        let mut o = Obs::ZERO;
        w.observe(&mut o);
        assert!(o.get(0) && o.get(COLS));
    }

    #[test]
    fn the_grid_shape_is_four_by_four() {
        assert_eq!(COLS * ROWS, 16);
        assert_eq!(Move::of(1).delta(), (1, 0));
        assert_eq!(Move::of(0).delta(), (0, 1));
    }
}
