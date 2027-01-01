# dianoia

The plug-and-play entry to the dianoia mind. One crate, one command, and a
measurement you can rerun: a blank mind is scored, trained, and scored
again on the same episodes.

```sh
cargo install dianoia
dianoia demo
```

On this Thor the bandit demo printed:

```text
world bandit
seed 1
sessions 20
evals 8
baseline-reward-sum -142
trained-reward-sum 230
improved yes
```

The blank mind scored -142 across eight frozen episodes. After twenty
training sessions the same episodes scored 230. The identity digest moved
because the evidence moved. `dianoia demo --save mind.dmnd` keeps the mind.

## What the command does

| command | what it shows |
|---------|----------------|
| `dianoia demo` | blank score, trained score, identity, concepts |
| `dianoia demo --world grid` | a shaped 4×4 floor, and transfer to unseen trap layouts |
| `dianoia demo --world sequence` | a world that needs conjunction concepts |
| `dianoia demo --world ttt` | one mind playing both sides, games moving toward draws |
| `dianoia session --world bandit` | one episode, then a mind file |
| `dianoia census --mind mind.dmnd` | the bits and concepts the mind counted |
| `dianoia live decide` / `learn` | one decision now, one outcome later |
| `dianoia worlds` | the worlds this build can open |

Every successful command prints `key value` lines. A failure prints one
line on stderr and exits 2.

Chess is included. Eight sessions move the identity and do not yet move
the score. The demo prints `outcomes 0-0` and `concepts 0` beside that
moved identity. A moved identity is not chess skill when the outcomes
stay 0-0: chess pays only at the end of a long game, and this mind does
not search. The published chess demo stays on the start position. The
current chess world is a playable stepper. Current chess is not strong.

## Use it from a program

```rust
use dianoia::{run_demo, DemoConfig};

let report = run_demo(&DemoConfig::bandit())?;
assert!(report.improved());
# Ok::<(), String>(())
```

Examples in this crate:

- `examples/plug_and_play.rs` — the bandit measurement
- `examples/live_step.rs` — decide, then count the outcome
- `examples/own_world.rs` — a world you write yourself

```sh
cargo run --release -p dianoia --example own_world
```

On this Thor that example scored 0 before training and 256 after 40
episodes. The rules that made it learn are in the example: each side of
the distinction has its own observation bit, action tags start at 1, and
an episode lasts long enough for the tie-break to try both actions.

## When to leave this crate

This crate pulls in the mind, the example worlds, chess, and the host
helpers. Use a component crate when the build should stay smaller or when
you need a piece this command does not expose.

| you want | depend on |
|----------|-----------|
| the mind only, `no_std` + `alloc` | `dianoia-core` |
| the example worlds, chess optional | `dianoia-worlds` |
| the separate tools and JSONL datasets | `dianoia-host` |
| the learning-curve bench | `dianoia-bench` from `dianoia-host` |

`docs/guide.md` and `docs/tutorial.md` walk through the demo.
`docs/components.md` shows the same mind through the split crates.
`docs/agents.md` is the command contract for a program that drives the
binary. The demo is a demo. It is not a proof.

The mind is integer-only and deterministic. It counts evidence and grows
conjunctions. It does not search, and it does not call a language model.

## License

MIT OR Apache-2.0.
