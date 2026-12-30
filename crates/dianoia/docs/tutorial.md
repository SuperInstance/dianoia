# Tutorial: watch a mind learn

This tutorial uses the `dianoia` command. The numbers below were measured
on host `thor` with the 0.2.0 release build. The demo is deterministic, so
the same seed prints the same sums.

## 1. Install and run the proof

```sh
cargo install dianoia
dianoia demo --save mind.dmnd
```

`demo` does four things:

1. Builds a blank mind with seed 1.
2. Freezes it and scores eight episodes. Learning is off, so the score is
   what the mind already believes.
3. Trains for the world's default number of sessions.
4. Freezes the trained mind and scores the same eight episodes again.

For the bandit, the measured sums were `-142` before and `230` after.
`improved yes` means the trained sum is higher. The identity lines are
SHA-256 digests of everything the mind believes. They differ because the
counters changed.

## 2. Read what it counted

```sh
dianoia census --mind mind.dmnd
```

The census prints the strongest bits and the admitted concepts. A line
such as `concept c0 bits b7,a0 evidence 62912-17664 born 28` means: this
conjunction was admitted at step 28, and since then it has been present
on outcomes counted 62912 positive and 17664 negative. Nothing in that
line was written by hand.

The bandit demo admitted 19 concepts. Before duplicate conjunctions were
refused, the same run admitted 263 rows, many of them copies. A copy spent
budget and counted the same evidence again in the score.

## 3. Try the other worlds

```sh
dianoia demo --world grid
dianoia demo --world sequence
dianoia demo --world ttt
dianoia demo --world chess
```

Measured on this Thor:

| world | sessions | blank sum | trained sum | what changed |
|-------|----------|-----------|-------------|--------------|
| bandit | 20 | -142 | 230 | the lucky arms |
| grid | 30 | -55 | 254 | unseen trap layouts |
| sequence | 30 | -768 | -238 | still below the best score, and higher than blank |
| ttt | 40 | 256, 8 decisive | 0, 0 decisive | self-play moved to draws |
| chess | 8 | 0, 0 decisive | 0, 0 decisive | identity moved, score did not |

Grid evaluation uses layouts the mind did not train on. The grid facet is
keyed by the shared observation bits, so a layout change is still the same
world.

## 4. Keep one episode

```sh
dianoia session --world bandit --seed 1 --save mind.dmnd
dianoia session --world bandit --seed 1 --mind mind.dmnd --frozen
```

The first command lets the mind learn and writes the file. The second
loads that file and plays without learning. A frozen session leaves the
identity where it was.

## 5. Learn one step at a time

A running host often knows the observation and the legal actions, and
learns the reward only afterwards.

```sh
dianoia live decide --world tutorial --bits 3,6 --actions 4 --mind live.dmnd
dianoia live learn --world tutorial --bits 3,6 --action 1 --actions 4 --reward 8 --mind live.dmnd
```

`decide` prints the action index. Pass that index to `learn` as `--action`.
The live mind admits conjunctions that predict failure as well as success.
The closed-world demo keeps the default, which admits a conjunction only
when it predicts success. On this Thor the failure setting helped the
sequence world and hurt the grid world.

## 6. Write your own world

`examples/own_world.rs` is a coin world. After 40 episodes the frozen
score on this Thor went from 0 to 256.

Three rules from that example matter for any new world:

- Give each side of a distinction its own observation bit. A clear bit is
  not a feature the mind can conjoin.
- Return action tags that set bits. Tag `0` writes no action bits, so the
  mind cannot tell that action apart from the observation alone.
- Let an episode last more than one step, or pass an advancing `--step` to
  `live decide`. A blank mind ties every action, and the tie-break is a
  function of the step. Step 0 repeated forever repeats one choice.

The `World` trait is the whole boundary. The mind never receives the
world's name as a feature, only bits, tags, and rewards.

## 7. Go to the component crates

When this command is more than you need, `docs/components.md` shows the
same loop with `dianoia-core`, `dianoia-worlds`, and `dianoia-host`.
