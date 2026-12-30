# RESULTS — dianoia (the domain-blind mind)

Task: generalize `SuperInstance/tiny-chess-agent` into a mind that develops
understanding of any world it is pointed at. Output: this workspace.
Date: 2026-12-31. Host: Linux x86_64, rustc 1.101.0, cargo 1.101.0.

Evidence labels:

- **[MEASURED]** — a number produced by a run in this directory (log in
  `logs/`).
- **[TEST]** — asserted by a test in this workspace (name given).
- **[LOG]** — captured in `logs/<file>`.

## 1. What was built

| component | where | what it does |
|-----------|-------|--------------|
| observation model | `dianoia-core/src/bits.rs` | 512 anonymous bits: 448 world bits, 64 action bits (32 tag + 16 count + spare) |
| fixed-point log2 | `dianoia-core/src/log2.rs` | the mind's only nonlinearity; 64-entry mantissa table, error < 2/64 bit **[TEST]** |
| facet (per-world knowledge) | `dianoia-core/src/facet.rs` | 512 bit counters + weights cache, concept table, 512-slot candidate cache |
| growth engine | `dianoia-core/src/learn.rs` | tier-1 evidence counting, candidate proposal (≤63/step), integer LLR admission, recency-weighted terminal credit with episode replay |
| policy head | `dianoia-core/src/policy.rs` | grid-of-16 argmax, SplitMix64 tie-break; exact and ternary heads |
| reason layer | `dianoia-core/src/reason.rs` | closed grammar over discovered concepts, bit addresses, evidence; parser for round-trips |
| session runner | `dianoia-core/src/session.rs` | episode loop: decide → speak → commit → act → learn; eligibility trace; zero-sum credit |
| mind files & identity | `dianoia-core/src/mind.rs` | canonical `DMND` encoding, SHA-256 identity digest over all counters and concepts |
| worlds | `dianoia-worlds/src/*` | grid, bandit, sequence, ttt (self-play), chess (via `chess-core`) |
| binaries | `dianoia-host/src/bin/*` | `dianoia-session`, `dianoia-dataset`, `dianoia-census`, `dianoia-bench` |

## 2. Gates

| gate | result | evidence |
|------|--------|----------|
| `cargo test` | 117 passed, 0 failed | **[LOG]** `logs/test-debug.log` |
| `cargo test --release` | 117 passed, 0 failed (pinned digests identical) | **[LOG]** `logs/test-release.log` |
| `cargo clippy --all-targets -- -D warnings` | clean | **[LOG]** `logs/clippy.log` |
| `cargo fmt --all --check` | clean | **[LOG]** `logs/fmt-check.log` |
| `cargo doc` (`-D warnings`) | clean | **[LOG]** `logs/doc.log` |

## 3. Understanding develops — the measured learning curves

One mind per world, trained over consecutive episodes (fresh episodes per
session), frozen and evaluated on unseen episodes at each checkpoint. All
runs: `--seed 1`, exact head, default config. **[LOG]** `logs/bench-suite.log`.

| world | blank baseline | after 20 | after 60 | after 120 | optimum | concepts |
|-------|---------------|-----------|----------|-----------|---------|----------|
| grid (unseen layouts) | **−7.5** | +12.6 | +18.9 | +9.4 | +39 | 257 |
| bandit | **−17.6** | +32.5 | +31.6 | +33.6 | +32 | 512 |
| sequence (reward / 128 steps) | **−96.4** | −38.9 | −32.6 | −14.4 | +43 | 512 |
| ttt (decisive rate) | **1.00** | 0.00 | 0.00 | 0.00 | 0.00 | 0 (tier-1) |
| chess | 0.0 | — | — | 0.0 | — | 0 |

Reading the table honestly:

- **Bandit**: converges to the two lucky arms (mean +33.6 vs +32 optimal —
  within episode variance). Tier-1 bit evidence alone solves it.
- **Grid**: generalizes to trap layouts never seen in training (the facet is
  keyed by shared observation semantics). The eval batches vary with
  layout luck (12.6 → 9.4 over checkpoints) but sit far above the −7.5
  baseline; trained paths run ~6 steps to the goal.
- **Sequence**: the world that needs concepts. Linear evidence cannot
  express "after (a,b) guess m"; the discovered conjunctions lift the
  frozen mind from the 1/8 chance floor to ~44% accuracy (optimal 67%),
  still climbing at 120 sessions. The concept budget (512) saturates.
- **Tic-tac-toe**: one mind plays both sides; as the shared understanding
  improves, the game converges to its value — every evaluation game is a
  draw, from a blank-mind baseline of 100% decisive. The tiny-agent
  signature (one weight matrix, both sides) raised to a whole world, and
  it happens in tier-1 alone.
- **Chess**: legal, deterministic self-play at ~138k decisions/s
  **[MEASURED]**, but no measurable learning in 20 games — 200-ply episodes
  with terminal-only credit. Playable, not strong: the same honesty as the
  tiny chess agent.

## 4. The census of a trained mind

`dianoia-census` over a mind trained 150 grid sessions **[LOG]**
`logs/census-grid.log`:

```text
facet ae5d0e28... steps 764
world grid outcomes 50240-8256 concepts 324/512
bits
  b2 evidence 12544-0 weight 6968      (column 2: always on winning paths)
  b19 evidence 0-3968 weight -6120     (mid-episode bucket: shaped −1)
  a1 evidence 38976-4032 weight 1672   (the East tag bit, ~10:1 evidence)
  b11 evidence 81856-14016 weight 1296 (goal-is-East)
concepts
  c3 bits b11,a0 evidence 42511-9872   (goal-is-East ∧ take-East, born step 46)
  c7 bits b11,b13 evidence 41418-9168  (goal-is-East ∧ goal-is-North)
```

Nothing in the census is hand-written: `c3` is the mind's own discovered
policy knowledge, and it is exactly the concept a grid world's author would
name "when the goal is East, take East".

## 5. Determinism and identity

- The identity of the mind after 40 episodes of the biased world is pinned
  by a test, debug and release: `134c23b2...` **[TEST]**
  `protocol::the_pinned_digest_is_stable`.
- A mind file is a mind, not a checkpoint: 20 + 20 episodes with a
  save/load in between equals 40 episodes straight through, identity
  bit-identical **[TEST]** `protocol::a_mind_file_continues_its_growth_exactly`.
- Frozen sessions move no counter **[TEST]**
  `protocol::a_frozen_session_moves_no_counters`.
- Every session reason round-trips through the grammar parser, and every
  published commitment equals `plato-room-core`'s own
  `SHA-256(salt || reason)` **[TEST]** `protocol::commitments_match_the_room_format`.

## 6. Decision budget

Frozen, release build, one thread **[MEASURED]** `logs/bench-suite.log`:

| world | decisions/s | per-step µs |
|-------|-------------|-------------|
| ttt | 183,673 | 5.4 |
| grid | 16,349 | 61.2 |
| bandit | 28,907 | 34.6 |
| sequence | 42,766 | 23.4 |
| chess | 137,836 | 7.3 |

The grid's per-step cost is dominated by its concept table (up to 512
concepts tested per candidate action); chess's by move generation inside
`chess-core`.

## 7. Hygiene

- No floating-point token exists in `dianoia-core` sources — enforced by a
  source-grep test **[TEST]** `hygiene::no_floating_point_in_the_mind`.
- Zero `unsafe` (`#![forbid(unsafe_code)]` across the workspace).
- One third-party dependency in the core (`plato-room-core`), plus
  `chess-core` behind the default `chess` feature of the worlds crate.

## 8. Thor, 2026-12-30

The original curves were measured on x86_64. The same benches were rerun on
host `thor` (aarch64, rustc 1.100.1) after the candidate-cache probe and the
recent-eligibility change, with negative concepts still off:

| world | baseline | after 20 or 30 | after 40 or 60 |
|-------|----------|----------------|----------------|
| bandit | −17.75 | +31.00 (20) | +26.25 (40) |
| sequence | −96.00 | −25.00 (30) | −23.50 (60) |
| grid | −6.88 | +24.88 (30) | +31.50 (60) |

Turning negative-concept admission on for every world moved sequence from
−23.50 to −15.00 at 60 sessions and moved grid from +31.50 to +18.88. The
default stays off. The live learner used by a running host turns it on,
because that host needs to remember failures.

The pinned biased-world digest moved to `5a0698bd...` when the mind file
became version 2. The identity now covers the admission flag.

## 9. Thor, 0.2.0 demo

`dianoia demo` on host `thor`, release build, seed 1, eight frozen evals.
Reward figures are integer sums over those eight episodes.

| world | sessions | blank sum | trained sum | concepts |
|-------|----------|-----------|-------------|----------|
| bandit | 20 | -142 | 230 | 19 |
| grid | 30 | -55 | 254 | 34 |
| sequence | 30 | -768 | -238 | 163 |
| ttt | 40 | 256 (8 decisive) | 0 (0 decisive) | 0 |
| chess | 8 | 0 (0 decisive) | 0 (0 decisive) | 0 |

The own-world example scored 0 before training and 256 after 40 episodes.

Refusing a duplicate conjunction changed the bandit concept count from 263
to 19 on this demo. The pinned biased-world digest stayed
`5a0698bd...`.

## 10. Open items

- Deeper conjunction vocabularies (triples, exceptions) and per-world
  concept budgets.
- A `Prior`-style world model behind the concepts (the direction the
  `csfl-sync` recipe layer pointed at).
- Mule-style concept transfer between worlds with shared bit semantics.
- A run on microcontroller hardware (the core is `no_std` + `alloc`).
- Real-hardware and network worlds (boat-agent style telemetry behind the
  `World` trait).
