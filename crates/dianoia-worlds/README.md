# dianoia-worlds

Example worlds for the dianoia mind: a shaped 4×4 grid, a dense bandit, an
order-2 Markov sequence, self-play tic-tac-toe, and chess via `chess-core`.

The grid is a 4×4 floor with one trap. A non-terminal step pays +1 when
the move reduces Manhattan distance to the goal, and −1 otherwise. The
goal pays +33, the trap pays −15, and the episode ends after 24 steps.

```toml
[dependencies]
dianoia-core = "0.3.1"
dianoia-worlds = "0.3.1"
```

Chess is the default feature. Disable default features to leave
`chess-core` out.

Call `begin_episode` before each session. The episode changes the layout
or the stream. The world id stays put, so the episodes count into one
facet.

For the demo command, depend on `dianoia` instead. For the mind alone,
depend on `dianoia-core`. The published chess demo stays on the start
position. Current chess is not strong.

`docs/guide.md` describes the worlds. `docs/agents.md` is the call
contract.
