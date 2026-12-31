//! # dianoia-worlds
//!
//! Example worlds for the domain-blind mind. Every world here is just an
//! implementation of [`dianoia_core::World`]: anonymous observation bits,
//! legal actions with stable tags, and outcome rewards. The mind knows
//! nothing about any of them — that is the point of the crate.
//!
//! | world | shape | reward structure | demonstrates |
//! |-------|-------|------------------|--------------|
//! | [`GridWorld`] | 4×4 grid, 4 moves, goal and one trap | +33 / −15, plus per-step Manhattan +1 / −1 | transfer across unseen trap layouts |
//! | [`Bandit`] | 8 arms, 64 pulls | dense ±1 per pull | tier-1 action-bit learning |
//! | [`Sequence`] | order-2 Markov chain over 8 symbols | dense ±1 per guess | discovered conjunction concepts |
//! | [`TicTacToe`] | self-play 3×3 | terminal ±32 | one mind, both sides, zero-sum credit |
//! | [`ChessWorld`] (feature `chess`) | real chess via `chess-core` | terminal ±32 | chess is just another world |
//!
//! The worlds are deterministic functions of their seeds: seeded worlds
//! draw from [`dianoia_core::world::WorldRng`]-style internal streams, never
//! from the host, so the same seed always replays the same episode for the
//! same action sequence.

#![forbid(unsafe_code)]

pub mod bandit;
pub mod grid;
pub mod sequence;
pub mod tictactoe;

#[cfg(any(test, doc))]
pub mod test_support;

#[cfg(feature = "chess")]
pub mod chess;

pub use bandit::Bandit;
pub use grid::GridWorld;
pub use sequence::Sequence;
pub use tictactoe::TicTacToe;

#[cfg(feature = "chess")]
pub use chess::ChessWorld;
