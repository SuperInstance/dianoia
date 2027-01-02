# dianoia-worlds guide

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

## Worlds

| World | Constructor | Notes |
|---|---|---|
| grid | `GridWorld::new(wseed)` | 4×4 floor, one trap. Goal +33, trap −15. Closed tags `1, 2, 4, 8`. |
| bandit | `Bandit::new(wseed)` | eight arms |
| sequence | `Sequence::new(wseed)` | order-2 Markov chain |
| ttt | `TicTacToe::new()` | self-play, no seed |
| chess | `ChessWorld::new()` | start position, no seed |

Call `begin_episode` before `run_session`. The episode number changes the
layout or the symbol stream. It does not change the world id, so every
episode of one world counts into one facet.

## Chess start position

`ChessWorld::new` opens `Position::startpos()`. Chess needs no seed.
There is one start position. The published chess demo stays on that
start position. Current chess is a playable stepper. Current chess is
not strong. A moved identity with `outcomes 0-0` is not chess skill.

Do not add a mate curriculum as a default teacher.

## Grid tags

Closed `GridWorld` tags stay `1, 2, 4, 8`. The live CLI uses tag
`index + 1`. Train and eval must use one map.

## Does not prove

A playable chess world does not prove chess strength. The published
chess demo stays on the start position.
