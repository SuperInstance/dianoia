# dianoia-worlds

Example worlds for the dianoia mind: a sparse grid, a dense bandit, an
order-2 Markov sequence, self-play tic-tac-toe, and chess via `chess-core`.

```toml
[dependencies]
dianoia-core = "0.2.0"
dianoia-worlds = "0.2.0"
```

Chess is the default feature. Disable default features to leave
`chess-core` out.

Call `begin_episode` before each session. The episode changes the layout
or the stream. The world id stays put, so the episodes count into one
facet.

For the demo command, depend on `dianoia` instead. For the mind alone,
depend on `dianoia-core`.
