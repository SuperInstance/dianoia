//! Tic-tac-toe: one mind playing both sides of a game.
//!
//! This is the house signature carried over from the tiny chess agent —
//! *one weight matrix, both sides read it* — in its purest form. The world
//! is zero-sum self-play ([`World::sides`] returns 2): X and O are the same
//! mind, the observation carries the side bit so concepts can be
//! side-conditional, and the terminal credit pays the winner's moves and
//! charges the loser's. A single facet serves both players, exactly as a
//! single weight matrix served White and Black.
//!
//! # Observation bits
//!
//! | bits | meaning |
//! |------|---------|
//! | 0..8 | one-hot X cells |
//! | 9..17 | one-hot O cells |
//! | 18 | X to move (0) or O to move (1) |
//! | 19..21 | move-count bucket (doubling) |
//!
//! Action `i` places the mover's mark in cell `i` (only empty cells are
//! legal); the action tag is `1 << i`.

use dianoia_core::bits::Obs;
use dianoia_core::world::{one_hot_bucket, world_id, Step, World};
use plato_room_core::Digest;

/// Cells on a side.
pub const SIDE: usize = 3;

/// Cells on the board.
pub const CELLS: usize = SIDE * SIDE;

/// Reward for the winner (the loser is charged the negated credit).
pub const WIN_REWARD: i16 = 32;

/// An empty cell.
const EMPTY: u8 = 0;
/// An X cell.
const X: u8 = 1;
/// An O cell.
const O: u8 = 2;

/// The eight winning lines, as cell triples.
const LINES: [[usize; 3]; 8] = [
    [0, 1, 2],
    [3, 4, 5],
    [6, 7, 8],
    [0, 3, 6],
    [1, 4, 7],
    [2, 5, 8],
    [0, 4, 8],
    [2, 4, 6],
];

/// Self-play tic-tac-toe, X moving first.
#[derive(Clone, Debug)]
pub struct TicTacToe {
    board: [u8; CELLS],
    /// The side to move: 0 = X, 1 = O.
    mover: u8,
    /// The side that moved last (255 = nobody yet).
    last: u8,
    /// Moves taken.
    moves: u32,
    /// True when the game ended.
    done: bool,
}

impl TicTacToe {
    /// A fresh game with X to move.
    pub fn new() -> TicTacToe {
        TicTacToe {
            board: [EMPTY; CELLS],
            mover: 0,
            last: u8::MAX,
            moves: 0,
            done: false,
        }
    }

    /// The board, `0` empty / `1` X / `2` O (for tests and reports).
    pub fn board(&self) -> [u8; CELLS] {
        self.board
    }

    /// The winner of the current position, if any.
    fn winner(&self) -> Option<u8> {
        for &[a, b, c] in LINES.iter() {
            let (x, y, z) = (self.board[a], self.board[b], self.board[c]);
            if x != EMPTY && x == y && y == z {
                return Some(x);
            }
        }
        None
    }

    fn mark_of(side: u8) -> u8 {
        if side == 0 {
            X
        } else {
            O
        }
    }

    /// The side to move.
    pub fn side_to_move(&self) -> u8 {
        self.mover
    }
}

impl Default for TicTacToe {
    fn default() -> Self {
        TicTacToe::new()
    }
}

impl World for TicTacToe {
    fn id(&self) -> Digest {
        // One ttt world: no seed, the game is the game.
        world_id("ttt", 0, &[CELLS as u64, WIN_REWARD as u64])
    }

    fn name(&self) -> &str {
        "ttt"
    }

    fn observe(&self, out: &mut Obs) {
        for (i, &cell) in self.board.iter().enumerate() {
            if cell == X {
                out.set(i);
            } else if cell == O {
                out.set(CELLS + i);
            }
        }
        if self.mover == 1 {
            out.set(2 * CELLS);
        }
        one_hot_bucket(out, 2 * CELLS + 1, 3, self.moves);
    }

    fn action_count(&self) -> u16 {
        if self.done {
            0
        } else {
            self.board.iter().filter(|&&c| c == EMPTY).count() as u16
        }
    }

    fn action_tag(&self, action: u16) -> u32 {
        // The k-th empty cell, by index order, gets the tag bit of its cell.
        let mut seen = 0u16;
        for (cell, &c) in self.board.iter().enumerate() {
            if c == EMPTY {
                if seen == action {
                    return 1u32 << cell;
                }
                seen += 1;
            }
        }
        0
    }

    fn act(&mut self, action: u16) -> Step {
        if self.done {
            return Step::terminal(0);
        }
        // Find the k-th empty cell; an out-of-range action is ignored as a
        // pass (never happens through the session, which only offers legal
        // counts).
        let mut cell = None;
        let mut seen = 0u16;
        for (i, &c) in self.board.iter().enumerate() {
            if c == EMPTY {
                if seen == action {
                    cell = Some(i);
                    break;
                }
                seen += 1;
            }
        }
        let cell = match cell {
            Some(c) => c,
            None => return Step::reward(0),
        };
        self.board[cell] = Self::mark_of(self.mover);
        self.last = self.mover;
        self.mover ^= 1;
        self.moves += 1;
        if self.winner().is_some() {
            self.done = true;
            // The mover that just played won: reward from their point of view.
            Step::terminal(WIN_REWARD)
        } else if self.moves as usize == CELLS {
            self.done = true;
            Step::terminal(0)
        } else {
            Step::reward(0)
        }
    }

    fn max_steps(&self) -> u32 {
        CELLS as u32
    }

    fn sides(&self) -> u8 {
        2
    }

    fn terminal_is_outcome(&self) -> bool {
        true
    }

    fn mover(&self) -> u8 {
        self.mover
    }

    fn last_mover(&self) -> u8 {
        if self.last == u8::MAX {
            0
        } else {
            self.last
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{TicTacToe, WIN_REWARD};
    use dianoia_core::bits::Obs;
    use dianoia_core::world::{Step, World};

    #[test]
    fn x_moves_first_and_the_tags_follow_cells() {
        let mut w = TicTacToe::new();
        assert_eq!(w.action_count(), 9);
        assert_eq!(w.action_tag(0), 1); // cell 0
        assert_eq!(w.action_tag(8), 1 << 8);
        assert_eq!(w.side_to_move(), 0);
        // X plays the centre (the 4th empty cell, index 4).
        let s = w.act(4);
        assert_eq!(s, Step::reward(0));
        assert_eq!(w.board()[4], 1);
        assert_eq!(w.side_to_move(), 1);
        assert_eq!(w.last_mover(), 0);
    }

    #[test]
    fn a_completed_line_wins_for_the_mover() {
        let mut w = TicTacToe::new();
        // X takes 0, 4, 8; O takes 1 and 2 in between.
        let s0 = w.act(0); // X cell 0
        let s1 = w.act(0); // O cell 1
        let s2 = w.act(2); // X cell 4 (the second empty cell)
        let s3 = w.act(0); // O cell 2
        let s4 = w.act(4); // X cell 8 (the fourth empty cell): X wins
        for s in [s0, s1, s2, s3] {
            assert_eq!(s, Step::reward(0));
        }
        assert!(s4.terminal);
        assert_eq!(s4.reward, WIN_REWARD);
        assert_eq!(w.last_mover(), 0);
        assert_eq!(w.action_count(), 0);
    }

    #[test]
    fn a_full_board_without_a_line_is_a_draw() {
        let mut w = TicTacToe::new();
        // A verified draw: X at 0, 2, 3, 5, 7; O at 1, 4, 6, 8.
        let x_cells = [0usize, 2, 3, 5, 7];
        let o_cells = [1usize, 4, 6, 8];
        let mut xi = 0;
        let mut oi = 0;
        let mut last = Step::reward(0);
        while w.action_count() > 0 {
            let cell = if w.side_to_move() == 0 {
                let c = x_cells[xi];
                xi += 1;
                c
            } else {
                let c = o_cells[oi];
                oi += 1;
                c
            };
            // Convert the absolute cell to the k-th empty index.
            let mut k = 0u16;
            for (i, &c) in w.board().iter().enumerate() {
                if c == 0 {
                    if i == cell {
                        break;
                    }
                    k += 1;
                }
            }
            last = w.act(k);
        }
        assert!(last.terminal);
        assert_eq!(last.reward, 0);
    }

    #[test]
    fn observations_stay_in_the_world_region() {
        let mut w = TicTacToe::new();
        let mut o = Obs::ZERO;
        for a in 0..9u16 {
            w.observe(&mut o);
            assert!(crate::test_support::world_region_ok(&o));
            if w.action_count() == 0 {
                break;
            }
            let _ = w.act(a % w.action_count());
        }
    }

    #[test]
    fn the_game_is_deterministic_for_an_action_sequence() {
        let run = || {
            let mut w = TicTacToe::new();
            (0..9)
                .map(|i| w.act(i % w.action_count().max(1)))
                .collect::<Vec<_>>()
        };
        assert_eq!(run(), run());
    }
}
