# Agent contract

This file is the interface for a program that runs the `dianoia` binary.
The binary is deterministic. The same arguments and the same mind file
produce the same stdout.

## Process

- Success: exit code 0. Stdout is zero or more lines. Each line is a key,
  one space, and a value. Split on the first space only.
- Failure: exit code 2. Stderr is one line. Stdout may be empty.
- Unknown command: exit code 2.

Do not parse stderr on success. Do not expect JSON from this binary.
`dianoia-dataset` from `dianoia-host` writes JSONL.

## Commands

```text
dianoia demo [--world bandit] [--sessions N] [--evals N] [--seed N] [--save PATH]
dianoia session --world grid [--seed N] [--wseed N] [--episode N] [--steps N] [--mind PATH] [--save PATH] [--frozen]
dianoia live decide --world NAME --bits 1,4 --actions N [--mind PATH] [--step N] [--seed N] [--admit-negative]
dianoia live learn --world NAME --bits 1,4 --action I --actions N --reward R --mind PATH [--save PATH] [--terminal] [--admit-negative]
dianoia census --mind PATH [--bits N] [--concepts N]
dianoia worlds
```

Default demo world is `bandit`. Default sessions: bandit 20, sequence 30,
grid 30, ttt 40, chess 8. Default evals: 8. Default seed: 1.

## Demo keys

Always present:

```text
world
seed
sessions
evals
baseline-reward-sum
trained-reward-sum
identity-before
identity-after
outcomes
steps
concepts
improved
```

`improved` is `yes` or `no`. For `ttt` and `chess`, `improved yes` means
the trained mind had fewer decisive games. Those worlds also print
`baseline-decisive` and `trained-decisive`.

`outcomes` is `positive-negative` counts from the trained facet. For
chess, `outcomes 0-0` with a moved identity means the step count moved
and no chess outcome was counted. That is not chess skill.

`--save PATH` adds `saved PATH` after the measurement. The file is a
`DMND` mind, version 3. Version-2 files still load.

## Live loop

1. `live decide` prints `action`, `score`, `steps`, `concepts`, `identity`.
2. The host applies that action index.
3. `live learn` receives the same `--bits`, the chosen `--action`, the
   same `--actions`, and an integer `--reward` in `-99..=99`.
4. `learn` writes the mind back to `--mind` unless `--save` is set.

A missing mind file starts a blank mind. Pass `--step` and advance it.
The default step is the mind's current step count.

`decide` records the observation, tag, count, and step on a sidecar
beside the mind file. Immediate `learn` keeps the per-step count.
`learn --terminal` then applies recency-weighted episode credit and
clears the trace. The sidecar is not part of the identity.

When `--world` is `grid`, `bandit`, `sequence`, `ttt`, or `chess`, the
live facet key is that closed world's own id. A closed eval of the saved
mind then reads the facet the live loop trained.

`--bits` is a comma-separated list of world-bit indexes in `0..447`.
`--actions` is the number of legal actions. `--action` is an index in
that range.

The live command stores tag `index + 1` for both `decide` and `learn`.
Tag 0 writes no action bits. The host still passes the printed action
index.

The live command and a closed grid eval use different tag maps. Live
tags are `index + 1`. Closed `GridWorld` tags stay `1, 2, 4, 8`. Train
and eval must use one map.

Negative-concept admission stays at the mind file's setting unless
`--admit-negative` is present. A mind trained with the flag off keeps it
off after one live learn.

## Session and census

`session` prints `world`, `steps`, `reward`, `termination`,
`identity-before`, `identity-after`, and `concepts`, then one reason and
commitment line per step in the same form `dianoia-session` prints:

```text
p  0 tag 0x0004 score       0 reason "grid p0 explore blank" commitment 6fbcbc00... reward 0
```

`--frozen` disables learning.

`census` requires an existing mind file. It prints `identity`, `seed`,
`facets`, `concepts`, `steps`, then one `facet` block with `bit` and
`concept` lines.

## Worlds

`dianoia worlds` prints one `world NAME` line per world in this build:
`grid`, `bandit`, `sequence`, `ttt`, `chess`.

## Library

A Rust agent can skip the process and call `dianoia::run_demo`. The
report fields match the demo keys. `DemoReport::lines` returns the same
stdout lines.
