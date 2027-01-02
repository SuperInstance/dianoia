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
| mind files & identity | `dianoia-core/src/mind.rs` | identity digest over admitted counters and concepts; version-3 files also store the candidate cache |
| worlds | `dianoia-worlds/src/*` | grid, bandit, sequence, ttt (self-play), chess (via `chess-core`) |
| binaries | `dianoia-host/src/bin/*` | `dianoia-session`, `dianoia-dataset`, `dianoia-census`, `dianoia-bench` |

## 2. Gates

| gate | result | evidence |
|------|--------|----------|
| `cargo test` | 140 passed, 0 failed | **[TEST]** workspace after the order-2 triple proposal |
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
- A mind file restores admitted evidence. The biased-world test 20 + 20
  episodes with a save/load in between equals 40 episodes straight
  through, identity bit-identical **[TEST]**
  `protocol::a_mind_file_continues_its_growth_exactly`. That biased world
  held 0 candidate slots at the save. Version-3 files also restore the
  candidate cache. A sequence run with a save after every session matches
  the uninterrupted identity, concept count, and frozen sum **[TEST]**
  `continuity::a_sequence_save_every_session_matches_uninterrupted_growth`.
  Version-2 files still load and start with an empty cache.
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
default stays off. The live command leaves that setting as the mind
file already has it, unless the caller passes `--admit-negative`.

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

The chess demo also prints `outcomes 0-0`. A moved identity with those
outcomes is not chess skill.

The own-world example scored 0 before training and 256 after 40 episodes.

Refusing a duplicate conjunction changed the bandit concept count from 263
to 19 on this demo. The pinned biased-world digest stayed
`5a0698bd...`.

## 10. Thor, candidate cache and live delayed credit

A version-3 mind file stores the candidate cache. The identity digest
still covers admitted evidence only. After 15 sequence sessions the
facet still held in-flight candidates; reload restored those slots.
Thirty sequence sessions with a save after every session matched the
uninterrupted identity, concept count, and frozen sum.

A sparse live grid loop paid 0 on non-terminal steps and credited the
terminal `+33` / `-15` through `learn --terminal`. After 30 sessions the
closed-world frozen sum on the same eight evals as the demo was `-184`.
The blank closed grid sum is `-55`. Terminal credit moved the live facet
(`pos` and `neg` totals were nonzero, and the closed eval read that
facet), and the frozen sum did not beat the blank mind. A dense live
bandit loop still preferred the lucky arms.

Closed demo scores stayed bandit `230`, grid `254`, and sequence `-238`
while the mind still proposed pairs only.

## 11. Thor, order-2 sequence triples

After the current pairs, the growth engine also proposes each pair of
salient world bits crossed with each kept action-tag bit. Pair admission,
`min_support` 24, and negative admission stayed as they were. Mind files
stayed version 3.

`dianoia demo` on host `thor`, release build, seed 1, eight frozen evals:

| world | sessions | blank sum | trained sum | concepts |
|-------|----------|-----------|-------------|----------|
| bandit | 20 | -142 | 230 | 30 |
| grid | 30 | -55 | 254 | 46 |
| sequence | 30 | -768 | -104 | 311 |

The sequence census held 183 pairs and 128 triples. Twenty-seven of those
triples were two context bits and one action bit, including `b4,b15,a0`.
A sequence save after every session matched uninterrupted growth: frozen
sum `-104`, 311 concepts. The sequence mind is still below the
main-successor sum of `348`.

## 12. Thor, growth settings on the sequence world

The candidate cache size is now a setting, and the demo takes every growth setting. Defaults are
unchanged. Mean frozen sums, 30 sessions, 8 evaluations:

| settings | seeds 1 to 4 | seeds 21 to 28 |
|----------|--------------|----------------|
| defaults (512 slots, support 24) | -88 | -135 |
| 4,096 slots | -73 | not run |
| 4,096 slots, support 8, negative concepts | 80 | **-12** |

The last row was chosen on seeds 1 to 4 and then tested once on seeds 21 to 28, registered beforehand
as E12 in SuperInstance/thor-experiments. It won 6 of 8 seeds where the rule was all 8, and missed the
goal of 75. It is not a default. On seeds 1 to 4 it also lowered the mean grid score from 178 to 126.
A plain counting table with the same training averages about 235, so the gap is still open.

## 13. Open items

- Exception concepts and per-world concept budgets.
- A `Prior`-style world model behind the concepts (the direction the
  `csfl-sync` recipe layer pointed at).
- Mule-style concept transfer between worlds with shared bit semantics.
- A run on microcontroller hardware (the core is `no_std` + `alloc`).
- Real-hardware and network worlds (boat-agent style telemetry behind the
  `World` trait).
