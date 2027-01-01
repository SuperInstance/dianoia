# dianoia-core guide

`dianoia-core` is the mind. It is `no_std` with `alloc`. Its only
dependency is `plato-room-core`. It has no worlds and no files.

```toml
[dependencies]
dianoia-core = "0.3.1"
```

## Supply a world

Implement `dianoia_core::World`:

- `observe` fills bits `0..447`
- `action_count` and `action_tag` describe the legal actions
- `act` returns a reward in `-99..=99` and whether the episode ended

Default `action_tag` is `index + 1`. Tag 0 writes no action bits.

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
evaluation. The identity stays put. Default session step cap is 200.

## Live decide and learn

```rust
use dianoia_core::live::{decide, learn, learn_terminal, LiveTraces};

let mut traces = LiveTraces::new();
let (action, score) = decide(&mut mind, "plant", &obs, &tags, step).unwrap();
learn(&mut mind, "plant", &obs, tags[action as usize], tags.len() as u16, reward);
```

`decide` returns an action index. `learn` counts the tag that was chosen,
not the index. `decide` itself does not keep the trace. A running host
that needs delayed credit records each decision on a `LiveTraces` keyed
by world name, then calls `learn_terminal`.

The core stays integer-only. A reporting layer outside the core may use
floating point. The mind may not.

## What this crate is not

This crate does not open the example worlds, write mind files, or run the
`dianoia demo` command. Those jobs belong to `dianoia-worlds`,
`dianoia-host`, and `dianoia`. The demo is a demo. It is not a proof.

## Does not prove

A moved identity digest does not prove skill. A successful `run_session`
does not prove that the world's bits are the right distinctions.
