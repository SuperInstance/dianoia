# dianoia-worlds agent contract

This crate supplies example `World` implementations.

## Call

- `GridWorld::new(wseed)`
- `Bandit::new(wseed)`
- `Sequence::new(wseed)`
- `TicTacToe::new()`
- `ChessWorld::new()` when feature `chess` is on
- `world.begin_episode(episode)` before `run_session`

Chess is the default feature. Disable default features to leave
`chess-core` out.

## Success

Each constructor returns a world that implements `dianoia_core::World`.
`observe` fills world bits. `action_count` and `action_tag` describe
legal actions. `act` returns a reward in `-99..=99`.

`ChessWorld::new` starts from `Position::startpos()`.

## Failure

This crate has no CLI. A caller that asks for chess with default features
off does not get `ChessWorld`. Record that the feature is off. Do not
invent a chess world.

## Invariants

- Worlds are deterministic functions of their seeds.
- `begin_episode` may change layout or stream. It does not change the
  world id.
- Closed `GridWorld` tags stay `1, 2, 4, 8`.
- Default `World::action_tag` is `index + 1`. Tag 0 writes no action bits.
- Chess needs no seed. There is one start position.
- The published chess demo stays on the start position.
- Current chess is not strong.
- Tic-tac-toe and chess are zero-sum self-play worlds.

## Out of scope

Mind updates, CLI tools, JSONL datasets, a chess engine, a mate
curriculum as a default teacher, and moving the published chess demo off
the start position. The mind belongs to `dianoia-core`. Host tools belong
to `dianoia-host`. The plug-and-play demo belongs to `dianoia`.

## Does not prove

A legal chess game does not prove chess skill. Current chess is not
strong. The published chess demo stays on the start position. A moved
identity with `outcomes 0-0` is not chess skill.
