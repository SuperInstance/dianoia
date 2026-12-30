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
dianoia live decide --world NAME --bits 1,4 --actions N [--mind PATH] [--step N] [--seed N]
dianoia live learn --world NAME --bits 1,4 --action I --actions N --reward R --mind PATH [--save PATH]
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
steps
concepts
improved
```

`improved` is `yes` or `no`. For `ttt` and `chess`, `improved yes` means
the trained mind had fewer decisive games. Those worlds also print
`baseline-decisive` and `trained-decisive`.

`--save PATH` adds `saved PATH` after the measurement. The file is a
`DMND` mind, version 2.

## Live loop

1. `live decide` prints `action`, `score`, `steps`, `concepts`, `identity`.
2. The host applies that action index.
3. `live learn` receives the same `--bits`, the chosen `--action`, the
   same `--actions`, and an integer `--reward` in `-99..=99`.
4. `learn` writes the mind back to `--mind` unless `--save` is set.

A missing mind file starts a blank mind. Pass `--step` and advance it.
The default step is the mind's current step count.

`--bits` is a comma-separated list of world-bit indexes in `0..447`.
`--actions` is the number of legal actions. `--action` is an index in
that range.

## Session and census

`session` prints `world`, `steps`, `reward`, `termination`,
`identity-before`, `identity-after`, and `concepts`. `--frozen` disables
learning.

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
