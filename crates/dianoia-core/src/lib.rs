//! # dianoia-core
//!
//! The domain-blind mind: a [`World`] is anonymous observation bits plus
//! actions plus an outcome signal, and the mind **develops understanding** of
//! whatever world it is pointed at.
//!
//! The design generalizes the tiny-chess-agent architecture (`SuperInstance/
//! tiny-chess-agent`) and keeps its invariants:
//!
//! - **One mind, many worlds.** All knowledge lives in [`Mind`] as a list of
//!   per-world [`Facet`]s. Two worlds (or the two sides of one game) read the
//!   same mind; only the world id and the seed differ, exactly as only a side
//!   bit and a seed differ between the two players of the tiny chess agent.
//! - **Integer only.** Observations are bits, counts are `u32`, weights are
//!   `i32`, scores accumulate in `i64`. No floating-point type exists anywhere.
//! - **Deterministic.** The same seed, the same world and the same step cap
//!   produce the same transcript, the same learned mind and the same identity
//!   digest, in debug and in release builds alike.
//! - **Identity is understanding.** The canonical encoding of a mind covers
//!   every evidence counter it owns, so [`Mind::identity_digest`] is a digest
//!   of what the mind currently believes. It changes as the mind learns.
//!
//! # How understanding grows
//!
//! Two tiers, both grown from experience, nothing hand-initialised:
//!
//! 1. **Bit statistics** (from the first step). Every observation bit and
//!    every action-tag bit keeps positive/negative outcome counts; the weight
//!    of a bit is its fixed-point log-odds of evidence. This is a linear
//!    world model plus a linear policy — the generalization of the tiny
//!    agent's hand-initialized linear weights, but *earned* by counting.
//! 2. **Concepts** (grown online). After every step the mind forms candidate
//!    conjunctions of currently salient bits (world bits crossed with the
//!    chosen action's tag bits, plus order-2 triples of two world bits and
//!    one action bit). Candidates are counted in a bounded cache;
//!    when a candidate reaches support and an integer mutual-information
//!    threshold, it is admitted to the concept table as an admitted
//!    [`Concept`] and starts contributing to every later decision. Concepts
//!    are the mind's own feature vocabulary: nobody tells it which
//!    conjunctions matter.
//!
//! # The decision
//!
//! For each legal action the mind scores
//!
//! ```text
//! score(a) = sum of bit weights over bits set in (world ∪ action-tag)
//!          + sum of concept weights over concepts active on that union
//! ```
//!
//! compared on a grid of 16 with a seeded SplitMix64 tie-break, exactly like
//! the tiny agent's policy head. Two heads exist: the exact `i32`/`i64` head
//! and a ternary head that projects weights to signs and scores with the
//! de-04 two-bits-per-trit packing of `ternary-engine-q32`.
//!
//! # The speech
//!
//! Every decision carries a reason from a closed grammar over discovered
//! concepts (`grid p12 seek concept 7 bits b4,b9,a2 evidence 18-7`) and the
//! commitment `SHA-256(salt || reason)` in the PLATO room format
//! (`plato-room-core::Commitment`). A room can take the commitment without a
//! format change.
//!
//! The crate is `no_std` (+ `alloc`) and has exactly one dependency,
//! `plato-room-core`, the same canonical-bytes/digest/commitment core the
//! tiny chess agent builds on.

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod bits;
pub mod facet;
pub mod json;
pub mod learn;
pub mod live;
pub mod log2;
pub mod mind;
pub mod policy;
pub mod reason;
pub mod session;
pub mod splitmix;
pub mod world;

pub use bits::{Obs, ACTION_BASE, ACTION_BITS, OBS_BITS, OBS_WORDS, WORLD_BITS};
pub use facet::{Candidate, Concept, Facet, CAND_SLOTS};
pub use json::Json;
pub use learn::{apply_terminal, candidate_llr, learn_step, Eligibility, MindConfigRef, SeenStep};
pub use live::{
    decide, decide_on, decide_recording, learn, learn_on, learn_terminal, live_world_id, LiveTraces,
};
pub use log2::{log2_fp, FP_ONE};
pub use mind::{Mind, MindConfig, DEFAULT_CONCEPT_BUDGET, FILE_VERSION};
pub use plato_room_core::Digest;
pub use policy::{choose_action, score_actions, FeatureMode, ScoredAction, SCORE_QUANTUM};
pub use reason::{parse_reason, BitKind, Reason, ReasonBasis, ReasonStance, Stance};
pub use session::{run_session, SessionConfig, SessionReport, StepRecord, Termination};
pub use splitmix::SplitMix64;
pub use world::{world_id, Step, World, WORLD_MAX_STEPS};
