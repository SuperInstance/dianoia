//! The chess world: real chess, as seen by a domain-blind mind.
//!
//! Nothing in this file knows how to play chess. `chess-core` generates
//! the legal moves and adjudicates; this adapter only *encodes*: the
//! position becomes anonymous bits, the legal moves become actions with
//! stable tags (the 16 move bits, so `g1f3` is the same action wherever it
//! is legal), and the adjudication becomes rewards. Chess drops from "the
//! whole agent" (in the tiny chess agent) to "one more world a mind can be
//! pointed at".
//!
//! # Observation bits
//!
//! | bits | meaning |
//! |------|---------|
//! | 4·sq .. 4·sq+2 | piece kind on square `sq` (1..6) |
//! | 4·sq+3 | the piece on square `sq` is Black |
//! | 256 | Black to move |
//! | 257..264 | legal-move count bucket (doubling) |
//! | 265 | the side to move is in check |
//!
//! Rewards are terminal only, the house zero-sum pattern: checkmate pays
//! +32 to the mover who delivered it (the opponent is charged −32 by the
//! session), stalemate and the fifty-move rule pay nothing. The mind is
//! not told any of this.
//!
//! # Honesty
//!
//! Like the tiny chess agent itself, a v0.1 mind in the chess world is a
//! *playable, deterministic opponent, not a strong one*: it plays legal
//! chess, explains every move, commits to its reasons and grows concepts
//! from mate experience. It is not going to out-play anything.

use chess_core::types::{color_of_state, kind_of_state, BLACK};
use chess_core::{Move, MoveList, Position, Status};

use dianoia_core::bits::Obs;
use dianoia_core::world::{one_hot_bucket, world_id, Step, World};
use plato_room_core::Digest;

/// Reward for delivering checkmate (the loser is charged the negated
/// credit by the session).
pub const MATE_REWARD: i16 = 32;

/// Ply cap of one episode, the same as the tiny chess agent's game runner.
pub const MAX_PLIES: u32 = 200;

/// The bit at which the side-to-move flag lives.
const SIDE_BIT: usize = 256;

/// The base of the legal-count bucket region.
const COUNT_BASE: usize = 257;

/// The bit at which the in-check flag lives.
const CHECK_BIT: usize = 265;

/// The chess world: one game of self-play from the start position.
#[derive(Clone, Debug)]
pub struct ChessWorld {
    pos: Position,
    /// Cached legal move tags of the current position (refreshed by
    /// `action_count`, read by `action_tag`), so scoring does not
    /// regenerate the legal list per action.
    legal: Vec<u32>,
    /// The side that moved last (255 = nobody yet).
    last: u8,
    /// Plies played.
    plies: u32,
}

impl ChessWorld {
    /// A game from the start position.
    pub fn new() -> ChessWorld {
        let mut w = ChessWorld {
            pos: Position::startpos(),
            legal: Vec::new(),
            last: u8::MAX,
            plies: 0,
        };
        w.refresh_legal();
        w
    }

    /// The current position (for tests and reports).
    pub fn position(&self) -> &Position {
        &self.pos
    }

    /// The FEN of the current position.
    pub fn fen(&self) -> String {
        self.pos.to_string()
    }

    fn refresh_legal(&mut self) {
        let list: MoveList = self.pos.legal_moves();
        self.legal = list
            .as_slice()
            .iter()
            .map(|m| u32::from(m.bits()))
            .collect();
    }
}

impl Default for ChessWorld {
    fn default() -> Self {
        ChessWorld::new()
    }
}

impl World for ChessWorld {
    fn id(&self) -> Digest {
        world_id("chess", 0, &[MAX_PLIES as u64, MATE_REWARD as u64])
    }

    fn name(&self) -> &str {
        "chess"
    }

    fn observe(&self, out: &mut Obs) {
        for sq in 0u8..64 {
            let state = self.pos.piece_at(sq);
            if state == 0 {
                continue;
            }
            let kind = kind_of_state(state);
            let base = 4 * sq as usize;
            // The kind in three bits (1..6), the color in the fourth.
            for b in 0..3 {
                if (kind >> b) & 1 == 1 {
                    out.set(base + b as usize);
                }
            }
            if color_of_state(state) == BLACK {
                out.set(base + 3);
            }
        }
        if self.pos.side_to_move() == BLACK {
            out.set(SIDE_BIT);
        }
        one_hot_bucket(out, COUNT_BASE, 8, self.legal.len() as u32);
        let status = self.pos.status();
        if status == Status::Check || status == Status::Checkmate {
            out.set(CHECK_BIT);
        }
    }

    fn action_count(&self) -> u16 {
        self.legal.len() as u16
    }

    fn action_tag(&self, action: u16) -> u32 {
        self.legal.get(action as usize).copied().unwrap_or(0)
    }

    fn act(&mut self, action: u16) -> Step {
        let tag = self.action_tag(action);
        if tag == 0 {
            // Not a legal action index: ignore as a pass (never happens
            // through the session).
            return Step::reward(0);
        }
        let mv = Move::from_bits(tag as u16);
        self.last = self.pos.side_to_move();
        self.pos.make_move(mv);
        self.plies += 1;
        self.refresh_legal();
        let status = self.pos.status();
        if status == Status::Checkmate {
            // The side to move is mated: the mover that just played wins.
            Step::terminal(MATE_REWARD)
        } else if status == Status::Stalemate
            || self.pos.is_fifty_move_draw()
            || self.plies >= MAX_PLIES
        {
            Step::terminal(0)
        } else {
            Step::reward(0)
        }
    }

    fn max_steps(&self) -> u32 {
        MAX_PLIES
    }

    fn sides(&self) -> u8 {
        2
    }

    fn terminal_is_outcome(&self) -> bool {
        true
    }

    fn mover(&self) -> u8 {
        self.pos.side_to_move()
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
    use super::{ChessWorld, MATE_REWARD, MAX_PLIES};
    use dianoia_core::bits::Obs;
    use dianoia_core::world::{Step, World};

    /// Find the action whose move goes from `from` to `to` (flags vary
    /// inside `chess-core`'s generator, so tags are matched by squares).
    fn find_by_squares(w: &ChessWorld, from: u8, to: u8) -> Option<u16> {
        (0..w.action_count()).find(|&a| {
            let m = chess_core::Move::from_bits(w.action_tag(a) as u16);
            m.from() == from && m.to() == to
        })
    }

    #[test]
    fn twenty_legal_moves_at_the_start() {
        let w = ChessWorld::new();
        assert_eq!(w.action_count(), 20);
        assert_eq!(
            w.fen(),
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"
        );
    }

    #[test]
    fn observations_stay_in_the_world_region() {
        let mut w = ChessWorld::new();
        let mut o = Obs::ZERO;
        for _ in 0..8 {
            w.observe(&mut o);
            assert!(crate::test_support::world_region_ok(&o));
            let _ = w.act(0);
        }
    }

    #[test]
    fn tags_are_the_move_bits() {
        let w = ChessWorld::new();
        let tags: Vec<u32> = (0..w.action_count()).map(|a| w.action_tag(a)).collect();
        // All distinct (a position's legal moves are distinct 16-bit
        // encodings) and within the u16 range.
        let mut sorted = tags.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), tags.len());
        assert!(tags.iter().all(|&t| t <= 0xffff));
    }

    #[test]
    fn the_fools_mate_pays_the_winner() {
        let mut w = ChessWorld::new();
        // 1. f3, e5, 2. g4, Qh4#: the four-ply checkmate. Squares are
        // `rank * 8 + file`, rank 0-based (the white back rank is 0).
        let line = [
            (13u8, 21u8), // f2f3
            (52, 36),     // e7e5
            (14, 30),     // g2g4
            (59, 31),     // d8h4, mate
        ];
        for (i, &(from, to)) in line.iter().enumerate() {
            let a = find_by_squares(&w, from, to)
                .unwrap_or_else(|| panic!("move {from}->{to} not legal"));
            let s = w.act(a);
            if i + 1 == line.len() {
                assert!(s.terminal);
                assert_eq!(s.reward, MATE_REWARD);
                assert_eq!(w.last_mover(), 1); // Black delivered mate.
            } else {
                assert_eq!(s, Step::reward(0));
            }
        }
        assert_eq!(w.action_count(), 0);
    }

    #[test]
    fn the_same_game_replays_from_the_same_actions() {
        let run = || {
            let mut w = ChessWorld::new();
            (0..12)
                .map(|i| w.act(i % w.action_count()).terminal)
                .collect::<Vec<bool>>()
        };
        assert_eq!(run(), run());
    }

    #[test]
    fn ids_are_stable() {
        assert_eq!(ChessWorld::new().id(), ChessWorld::new().id());
        assert_eq!(MAX_PLIES, 200);
    }
}
