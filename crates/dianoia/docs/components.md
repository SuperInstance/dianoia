# Using the component crates

The `dianoia` crate is the demo in one dependency. The same mind is split
so a smaller program can take only the piece it needs. The demo is a
before-and-after integer score. It is not a proof.

## dianoia-core

`dianoia-core` is the mind. It is `no_std` with `alloc`, and its only
dependency is `plato-room-core`. It has no worlds and no files.

```toml
[dependencies]
dianoia-core = "0.3.1"
```

You supply a type that implements `dianoia_core::World`:

- `observe` fills bits `0..447`
- `action_count` and `action_tag` describe the legal actions
- `act` returns a reward in `-99..=99` and whether the episode ended

Then:

```rust
use dianoia_core::{run_session, Mind, SessionConfig};

let mut mind = Mind::blank(1);
let report = run_session(&mut world, &mut mind, &SessionConfig::default());
let bytes = mind.encode();
let again = Mind::decode(&bytes).unwrap();
assert_eq!(mind.identity_hex(), again.identity_hex());
```

`SessionConfig { learn: false, ..SessionConfig::default() }` is an
evaluation. The identity stays put.

For a host that decides now and learns later, use `dianoia_core::live`:

```rust
use dianoia_core::live::{decide, learn, learn_terminal, LiveTraces};

let mut traces = LiveTraces::new();
let (action, score) = decide(&mut mind, "plant", &obs, &tags, step).unwrap();
learn(&mut mind, "plant", &obs, tags[action as usize], tags.len() as u16, reward);
// After the last step of an episode, credit the earlier decisions:
// learn_terminal(&mut mind, &mut traces, id, "plant", reward);
```

`decide` itself does not keep the trace. A running host that needs
delayed credit records each decision on a `LiveTraces` keyed by world
name, then calls `learn_terminal`. Immediate `learn` keeps the per-step
count. The trace is not part of the identity.

`tags` are the world's stable action tags, not the indexes. `learn` counts
the tag that was chosen. Tag 0 writes no action bits. The live CLI uses
tag `index + 1`.

The core stays integer-only. A reporting layer outside the core may use
floating point. The mind may not.

## dianoia-worlds

`dianoia-worlds` implements `World` for the grid, the bandit, the
sequence, tic-tac-toe, and chess.

```toml
[dependencies]
dianoia-core = "0.3.1"
dianoia-worlds = "0.3.1"
```

Chess is on by default. Drop it when the binary should not link
`chess-core`:

```toml
dianoia-worlds = { version = "0.3.1", default-features = false }
```

Call `begin_episode` before `run_session`. The episode number changes the
layout or the symbol stream. It does not change the world id, so every
episode of one world counts into one facet.

## dianoia-host

`dianoia-host` is the std side: mind files, world names, and the separate
binaries.

```sh
cargo install dianoia-host
dianoia-session --world grid --seed 1 --save mind.dmnd
dianoia-dataset --world sequence --sessions 40 --out dataset.jsonl --save mind.dmnd
dianoia-census --mind mind.dmnd
dianoia-bench --world bandit --train 20 --eval-every 20 --evals 8
dianoia-live decide --world tutorial --bits 3,6 --actions 4 --mind live.dmnd
```

Use the host binaries when you want the full session transcript, a JSONL
row for every step, or the bench timing. Use `dianoia` when you want one
command and the before-and-after measurement.

A missing mind path starts a blank mind. A file that is not a mind is an
error. Mind files are `DMND` bytes, version 3, and they store the
candidate cache. Version-2 files still load. The identity digest covers
admitted evidence, not the cache.

## What stays the same

Whichever crate you depend on, these stay true:

- The same seed, world, and steps replay the same transcript and the same
  identity, in debug and in release.
- The identity digest covers the evidence. It changes when the mind learns
  and stays still when the mind is frozen.
- A conjunction is admitted once. A second copy is refused.
- Negative-concept admission is off unless the caller turns it on.
  The live command does that only when `--admit-negative` is present.

The measured curves for the example worlds are in the repository
`RESULTS.md`.
