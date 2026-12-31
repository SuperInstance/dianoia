# dianoia

A domain-blind mind that **develops understanding of whatever world you
point it at** — organically, deterministically, in pure integers.

`dianoia` is the generalization of
[`SuperInstance/tiny-chess-agent`](https://github.com/SuperInstance/tiny-chess-agent):
the chess agent's architecture (one shared weight matrix with a canonical
SHA-256 identity, integer-only features, a deterministic grid-argmax policy,
a closed reason grammar, room-compatible salted commitments) is lifted off
chess and made into a **mind** that can be pointed at any domain. Chess
becomes one world of five in `dianoia-worlds`; the other four are not games
at all.

The name is Plato's: on the divided line, *dianoia* is the stage of
**discursive, developing understanding** — the stage above fixed beliefs
(*pistis*), which is exactly what the tiny chess agent ships (hand-written
weights, no learning), and the stage this crate's mind lives in.

## What it does

Point a mind at a world. It knows nothing about the world — not its name,
not its rules, not what any of its 448 observation bits mean. Then:

- **It counts.** Every set observation bit and every action-tag bit keeps
  positive/negative outcome counters. A bit's weight is its fixed-point
  log-odds: evidence, crystallized. This is the tiny agent's linear
  weights, but earned, not hand-initialized.
- **It discovers concepts.** After every step the mind proposes candidate
  conjunctions (salient world bits crossed with the chosen action's tag
  bits, the salient bits paired with each other, and each of those pairs
  crossed with a kept action bit), counts their outcomes in a bounded
  cache, and admits to the concept table those that pass an integer
  mutual-information threshold.
  Nobody tells it which conjunctions matter. The concept table is the
  mind's own feature vocabulary, grown from zero.
- **It decides.** Every legal action is scored
  `Σ bit weights + Σ concept weights`, compared on a grid of 16 with a
  seeded SplitMix64 tie-break — the tiny agent's policy head, unchanged.
  Exploration is not scheduled: while weights are small they sit inside one
  grid cell, everything ties and the tie-break explores; as evidence
  accumulates the mind commits. Annealing is emergent.
- **It speaks.** Every decision carries a reason from a closed grammar over
  what the mind actually knows — discovered concepts, bit addresses,
  evidence counts:
  `grid p12 seek concept 7 bits b4,b9,a2 evidence 18-7` — and the
  commitment `SHA-256(salt || reason)` in the exact PLATO room format
  (`plato-room-core::Commitment`), so a room can take it unchanged.
- **It has one identity, which is its understanding.** The canonical
  encoding of a mind covers every evidence counter and every concept, so
  the identity digest *is* what the mind currently believes. It moves as
  the mind learns; it is bit-stable when frozen.

## One mind, many worlds

The tiny agent's signature — *one weight matrix, both sides read it* — is
raised one level: **one mind, every world reads it**. A mind holds one
facet per world it has ever met, namespaced by the world's own identity.
Point one mind at a grid, a bandit, a Markov sequence and chess, and it
holds four distinct understandings in one evolving identity. The two sides
of tic-tac-toe and chess read the *same* facet, exactly as White and Black
read the same matrix in the tiny agent.

The facet key is the world's **semantically stable** identity: the bandit
keys by its arm structure, the sequence by its transition table, the grid
by its shared observation semantics (every trap layout is one world — so
grid knowledge *transfers across layouts*), chess by the game itself.

## The worlds in `dianoia-worlds`

| world | shape | reward structure | what it demonstrates |
|-------|-------|------------------|---------------------|
| `grid` | 4×4 floor, goal + one trap, 4 moves | +33 / −15, plus per-step Manhattan +1 / −1 | shaped steps, terminal credit, and transfer across unseen layouts |
| `bandit` | 8 arms, 2 secretly lucky, 64 pulls | dense ±1 per pull | tier-1 (linear) learning alone |
| `sequence` | order-2 Markov chain over 8 symbols | dense ±1 per guess | the concept tier is *necessary*: linear evidence cannot represent "after (a, b), guess m" |
| `ttt` | self-play tic-tac-toe | terminal ±32, zero-sum | one mind, both sides, the game converging to its value |
| `chess` | real chess via `chess-core` | terminal ±32, zero-sum | chess is just another world |

All are deterministic functions of their seeds. See `RESULTS.md` for the
measured learning curves of each — the bandit mind climbs from −17.6 to
+33 (optimal +32), the sequence mind from 12.5% chance to ~44% accuracy
(optimal 67%), the tic-tac-toe mind drives its own games from 100%
decisive to 100% draws, and the grid mind generalizes to trap layouts it
has never seen.

## Quickstart

The plug-and-play crate is `dianoia`. It installs one command and runs the
before-and-after measurement:

```sh
cargo install dianoia
dianoia demo --save mind.dmnd
dianoia census --mind mind.dmnd
```

On this Thor the bandit demo scored `-142` before training and `230`
after. The walkthrough is `crates/dianoia/docs/tutorial.md`. The command
contract for programs is `crates/dianoia/docs/agents.md`. The split crates
are documented in `crates/dianoia/docs/components.md`.

From a checkout:

```sh
cargo test
cargo test --release
cargo clippy --all-targets -- -D warnings
cargo fmt --all --check
bash scripts/validate.sh   # all gates, output in logs/
cargo run --release -p dianoia -- demo
```

## The four binaries

### `dianoia-session` — live one episode

```sh
cargo run --release --bin dianoia-session -- --world grid --seed 1
```

```text
identity-before a2ca8b2ebb9fe3f7fd3c234ccb643156b51d5963fc91b563dbb7990998e586e6
mode exact
p  0 tag 0x0004 score       0 reason "grid p0 explore blank" commitment 6fbcbc00... reward 0
...
identity-after 3c8f2b1a... (the mind has grown)
```

`--world grid|bandit|sequence|ttt|chess`, `--seed`, `--steps`, `--mode
exact|ternary`, `--frozen` (no learning: a pure evaluation), `--mind
PATH` / `--save PATH` (mind files).

### `dianoia-dataset` — watch understanding develop

```sh
cargo run --release --bin dianoia-dataset -- --world sequence --sessions 40 \
    --out dataset.jsonl --save mind.dmnd
```

One JSONL row per decided step — observation, action, score, reason,
commitment, reward, active concepts, and the mind's identity after the
session — plus a mind file you can keep training.

### `dianoia-census` — what the mind understands

```sh
cargo run --release --bin dianoia-census -- --mind mind.dmnd
```

One section per facet: the strongest bit signals with their evidence, and
the concept table with each concept's conjunction and evidence. Nothing in
a census is hand-written; everything was counted. A grid-trained mind
shows `c3 bits b11,a0 evidence 42511-9872` — "when the goal is East, take
East", discovered at step 46, with 81% positive evidence **[MEASURED,
`logs/census-grid.log`]**.

### `dianoia-live` — one step, then keep the mind

```sh
dianoia-live decide --world thor-harness --bits 3,6 --actions 4 --mind mind.dmnd
dianoia-live learn --world thor-harness --bits 3,6 --action 1 --actions 4 --reward 8 --save mind.dmnd
```

Live tags are `index + 1`, so action 0 is visible. Negative-concept admission stays at the mind file's setting unless `--admit-negative` is present. The closed worlds keep the default, which admits only positive evidence: on this Thor the negative setting helped the sequence world and hurt the grid.

`decide` records the observation on a live eligibility sidecar beside the mind file. Immediate `learn` keeps the per-step count. `learn --terminal` then applies the same recency-weighted episode credit the session runner uses and clears the trace. The sidecar is host state, not part of the identity. When `--world` names a closed world this host can open, the live facet key is that world's own id, so a closed eval reads the facet the live loop trained.

### `dianoia-bench` — the learning curve

```sh
cargo run --release --bin dianoia-bench -- --world grid --train 120 --eval-every 20 --evals 16
```

Trains one mind over N sessions and, at checkpoints, freezes it and
evaluates on fresh episodes: the honest measure of whether understanding
develops. For zero-sum worlds it also reports the decisive rate — a shared
mind improving both sides drives the game toward its value.

## The mind file

A mind file is `magic "DMND"`, version, seed, configuration, every
facet's counters and concepts, and the candidate cache. The identity
digest covers the admitted evidence: counters and concepts. The cache is
scratch the mind is still counting. Save it, load it, keep training it:
version-3 files restore the in-flight candidates, so a sequence run with
a save after every session matches uninterrupted growth. Version-2 files
still load; they restore admitted evidence and start with an empty cache.
The identity of a loaded mind matches the identity that was saved.

## Architecture

| crate | role |
|-------|------|
| `dianoia` | plug-and-play library and the `dianoia` command: demo, session, census, live steps |
| `dianoia-core` | the mind: bits, evidence, concepts, policy, reason, commitments, session, mind files. `no_std` + `alloc`, one dependency (`plato-room-core`), `#![forbid(unsafe_code)]` |
| `dianoia-worlds` | five example worlds behind the `World` trait, including chess via `chess-core` (default feature) |
| `dianoia-host` | the separate binaries, including `dianoia-live`; argument parsing, printing, mind-file I/O |

The `World` trait is the whole interface between the mind and any domain:

```rust
pub trait World {
    fn id(&self) -> Digest;               // the facet key (semantically stable)
    fn name(&self) -> &str;
    fn observe(&self, out: &mut Obs);     // fill bits 0..447
    fn action_count(&self) -> u16;        // 0 = episode over
    fn action_tag(&self, action: u16) -> u32; // stable action identity
    fn act(&mut self, action: u16) -> Step;   // reward + terminal
    fn max_steps(&self) -> u32;
    fn sides(&self) -> u8;                // 1, or 2 for zero-sum self-play
    fn mover(&self) -> u8;
    fn last_mover(&self) -> u8;
    fn terminal_is_outcome(&self) -> bool; // credit the episode, or not
    fn begin_episode(&mut self, episode: u64);
}
```

Wrap anything in this — a simulator, a database query planner, a robot, a
market — and the same mind starts developing understanding of it.

## Invariants (all test-pinned)

- **Integer only.** `u32` counters, `i32` weights, `i64` scores; the only
  nonlinearity is a fixed-point `log2` (error < 2/64 bit). No
  floating-point token exists in the crate sources — enforced by a
  source-grep test.
- **Deterministic.** Same seed, same world, same steps: same transcript,
  same reasons, same commitments, same grown mind — pinned digests, debug
  and release bit-identical.
- **Bounded.** Candidate cache 512 slots, concept budget 512 per facet,
  eligibility 2048 records, ≤63 candidate conjunctions per step.
- **Honest.** Exploration is emergent, admission is information-theoretic,
  failure frees the slot. Chess at v0.1 is a playable deterministic
  opponent, not a strong one — the same honesty as the tiny chess agent.

## Limits

- The mind is a one-step scorer with discovered conjunctions: no lookahead,
  no search, no world-model rollout. Deep-credit domains (chess) learn very
  slowly; dense-signal domains (bandit, sequence, grid) learn in minutes.
- Concept conjunctions are pairs, plus order-2 triples of two salient
  world bits and one action-tag bit. Exceptions and deeper conjunctions
  remain future work.
- The candidate cache is a fixed open-addressing table: hash collisions
  restart counting.
- Terminal credit is recency-weighted (halving per step of age); the
  schedule is fixed, not learned.
- Nothing has been compiled for or run on microcontroller hardware (the
  core is `no_std`+`alloc` in preparation).

## Meshing with the estate

`dianoia` builds directly on the SuperInstance ecosystem crates and keeps
their formats:

- `plato-room-core` — canonical bytes, SHA-256 digests, `Commitment`
  (`SHA-256(salt || reason)`): every dianoia reason is committable to a
  PLATO room without conversion, and every digest follows the house
  canonical-encoding pattern.
- `chess-core` — the chess world is a thin adapter: position to anonymous
  bits, legal moves to tagged actions, adjudication to rewards.
- `ternary-engine-q32` — the ternary head's sign projection and the de-04
  trit convention (two bits per trit) match the engine's packing.
- The tiny chess agent's decision head (grid-of-16 argmax, seeded
  SplitMix64 tie-break, never jitter a score) is kept verbatim.

## License

MIT OR Apache-2.0. See `LICENSE-MIT` and `LICENSE-APACHE`.
