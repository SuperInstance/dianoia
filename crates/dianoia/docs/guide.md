# dianoia guide

The `dianoia` crate is the plug-and-play entry: one library and one command.
The command trains a blank mind and prints a before-and-after integer score.
That measurement is a demo. It is not a proof.

```sh
cargo install dianoia
dianoia demo
```

Default demo world is `bandit`. Default seed is 1. Default evals are 8.
Default sessions: bandit 20, sequence 30, grid 30, ttt 40, chess 8.

## What the demo does

1. Builds a blank mind with the chosen seed.
2. Freezes it and scores the eval episodes. Learning is off.
3. Trains for the world's session count.
4. Freezes the trained mind and scores the same eval episodes again.

`improved yes` means the trained sum is higher than the blank sum, except
for `ttt` and `chess`, where it means the trained mind had fewer decisive
games. A higher sum is a demo result. It is not a proof of skill, transfer,
or that a later host will see the same world.

On host `thor`, the 0.3.0 bandit demo with seed 1 and eight frozen evals
printed blank sum `-142` and trained sum `230`. Those figures are a local
measurement. The portable contract is the command, the keys, and the
integer comparison.

## Other worlds

```sh
dianoia demo --world grid
dianoia demo --world sequence
dianoia demo --world ttt
dianoia demo --world chess
```

Grid evaluation uses layouts the mind did not train on. Sequence needs
conjunction concepts. After training, the sequence trained sum can still
sit below a main-successor baseline. Tic-tac-toe is self-play.

The published chess demo stays on the start position. `ChessWorld::new`
opens `Position::startpos()`. Each chess session builds a new chess world,
so the game starts from that same start position. Current chess is a
playable stepper. Current chess is not strong. After eight sessions the
identity can move while `outcomes` stay `0-0` and `concepts` stay 0. A
moved identity is not chess skill.

## Census, session, and live

```sh
dianoia demo --save mind.dmnd
dianoia census --mind mind.dmnd
dianoia session --world bandit --seed 1 --save mind.dmnd
dianoia live decide --world tutorial --bits 3,6 --actions 4 --mind live.dmnd
dianoia live learn --world tutorial --bits 3,6 --action 1 --actions 4 --reward 8 --mind live.dmnd
```

`census` needs an existing mind file. `live decide` prints an action index.
Pass that index to `live learn` as `--action`. The live command stores tag
`index + 1`. Closed `GridWorld` tags stay `1, 2, 4, 8`. Train and eval must
use one map.

Negative-concept admission stays off unless `--admit-negative` is present.

## Library

```rust
use dianoia::{run_demo, DemoConfig};

let report = run_demo(&DemoConfig::bandit())?;
assert!(report.improved());
# Ok::<(), String>(())
```

`DemoReport::lines` returns the same stdout lines the command prints.

## Component crates

Use `dianoia-core` when the mind is the only piece you need. Use
`dianoia-worlds` for the example worlds. Use `dianoia-host` for the
separate tools and JSONL datasets. `docs/components.md` shows that split.
`docs/tutorial.md` walks through the demo. `docs/agents.md` is the command
contract.

## Does not prove

The demo does not prove chess skill, sequence optimality, or that a live
host used the same tag map as a closed eval. Current chess is not strong.
The published chess demo stays on the start position.
