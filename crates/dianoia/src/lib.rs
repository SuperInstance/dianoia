//! # dianoia
//!
//! The plug-and-play entry to the dianoia mind. Depend on this crate when
//! you want the whole proof in one place: the mind, the example worlds, and
//! a demo that trains a blank mind and measures whether understanding grew.
//!
//! ```no_run
//! use dianoia::{run_demo, DemoConfig};
//!
//! let report = run_demo(&DemoConfig::bandit()).expect("bandit demo");
//! assert!(report.trained_reward_sum > report.baseline_reward_sum);
//! ```
//!
//! The mind itself stays in [`dianoia_core`]. The example worlds stay in
//! [`dianoia_worlds`]. The separate binaries stay in `dianoia-host`. This
//! crate re-exports the pieces a first program needs and adds [`run_demo`].
//!
//! Use the component crates directly when you want a smaller build:
//!
//! - `dianoia-core` is `no_std` + `alloc` and knows nothing about worlds.
//! - `dianoia-worlds` adds the example worlds. Turn the `chess` feature off
//!   to drop `chess-core`.
//! - `dianoia-host` installs the separate tools: `dianoia-session`,
//!   `dianoia-dataset`, `dianoia-census`, `dianoia-bench`, `dianoia-live`.
//!
//! The command `dianoia demo` is the same measurement as [`run_demo`].

#![forbid(unsafe_code)]

pub mod demo;

pub use demo::{run_demo, DemoConfig, DemoReport, WORLD_NAMES};
pub use dianoia_core::{
    live, run_session, world_id, Mind, Obs, SessionConfig, SessionReport, Step, World, WORLD_BITS,
};
pub use dianoia_worlds::{Bandit, GridWorld, Sequence, TicTacToe};
pub use plato_room_core::Digest;

#[cfg(feature = "chess")]
pub use dianoia_worlds::ChessWorld;

/// The component crates, for a program that wants to name them directly.
pub use dianoia_core;
pub use dianoia_host;
pub use dianoia_worlds;
