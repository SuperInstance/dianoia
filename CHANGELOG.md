# Changelog

All notable changes to this crate are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project
uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.3.1] - 2027-01-01

### Fixed

- `dianoia-core`'s `record_decision` carries a justified
  `#[allow(clippy::too_many_arguments)]`. The eight parameters are already
  published API; grouping them into a struct would break every caller for
  a lint. No behaviour changes.
- One test line in `dianoia-core` is reformatted to the current rustfmt.
  The expression is identical.

### Added

- A GitHub Actions workflow: tests, doctests, clippy with warnings denied,
  `cargo fmt --check`, docs with warnings denied, and a test run on the
  declared MSRV (1.77).

## [0.3.0] - 2026-12-31

### Added

- After the current pairs, the mind also proposes order-2 triples: each
  pair of salient world bits crossed with each kept action-tag bit. On
  this Thor the sequence demo moved from `-238` to `-104` with 311
  concepts, including 27 context-and-action triples. Grid stayed `254`
  and bandit stayed `230`. The sequence mind is still below the
  main-successor sum of `348`.

### Fixed

- Live CLI tags are `index + 1`, so action 0 writes action bits and can be
  learned.
- Live decide and learn leave negative-concept admission at the mind
  file's setting unless `--admit-negative` is present.
- `dianoia demo` prints facet outcomes beside the identity. A chess
  identity that moved with `outcomes 0-0` is not chess skill.
- `dianoia session` prints the same reason and commitment lines as
  `dianoia-session`.
- The published grid description matches the 4×4 shaped world: one trap,
  +33 / −15, and per-step Manhattan +1 / −1.
- Mind files are version 3 and store the candidate cache. Version-2 files
  still load. The identity digest still covers admitted evidence only.
- Live `decide` records an eligibility trace. `learn --terminal` credits
  that trace with the episode reward. A closed-world name uses that
  world's own facet key.

## [0.2.0] - 2026-12-30

### Added

- `dianoia`: the plug-and-play crate. `dianoia demo` scores a blank mind,
  trains it, and scores the same episodes again. The same crate carries
  the tutorial, the component guide, and the agent command contract.
- Examples: the bandit proof, one live step, and a world written outside
  the example set.

### Fixed

- A conjunction is admitted once. A second copy used to spend concept
  budget and count the same evidence again in the score. On the bandit
  demo the trained mind now holds 19 concepts, where the same run
  previously held 263.

## [0.1.0] - 2026-12-30

### Added

- `dianoia-live`: one decision and one outcome at a time, so a running host
  can keep a mind file and continue it. The live mind admits conjunctions
  that reliably predict failure as well as success.
- Candidate cache probes a short window instead of discarding a collision.
- A full eligibility trace keeps the recent decisions.

### Changed

- Mind files are version 2. The configuration records whether negative
  concepts are admitted. The default stays off: on this Thor, turning it on
  for every world lifted the sequence world and lowered the grid world.

### Added

- `dianoia-core`: the domain-blind mind. 512-bit anonymous observations
  (448 world bits + 64 action bits), tier-1 evidence counters with
  fixed-point log-odds weights, an online concept-discovery engine
  (candidate conjunctions, bounded cache, integer log-likelihood
  admission, weakest-first eviction), a deterministic grid-of-16 argmax
  policy with SplitMix64 tie-breaks, a closed reason grammar over
  discovered concepts, PLATO-room salted commitments, per-world facets
  under one evolving identity digest, and canonical mind files
  (`DMND`) with encode/decode.
- Two decision heads: exact `i32`/`i64` and a ternary sign-projection
  head in the de-04 trit convention.
- `dianoia-worlds`: grid (shaped sparse, layout-transferring), bandit
  (dense), sequence (order-2 Markov, concept-dependent), self-play
  tic-tac-toe and real chess via `chess-core`, all behind one `World`
  trait with episode support and zero-sum credit.
- `dianoia-host`: the `dianoia-session`, `dianoia-dataset`,
  `dianoia-census` and `dianoia-bench` binaries.
- Tests: pinned identity digests (debug = release), mind-file continuity
  (save/load mid-life equals uninterrupted growth), commitment format
  against `plato-room-core`, reason-grammar round-trips, per-world
  learning-curve assertions, hygiene source grep (no floating point),
  and world-rule tests (fool's mate, draws, buckets).
