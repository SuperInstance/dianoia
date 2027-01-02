# Agent contract

This file is the interface for a program that runs the `dianoia` binary.
The binary is deterministic. The same arguments and the same mind file
produce the same stdout.

The demo is a before-and-after integer score. It is not a proof.

## Call

```text
dianoia demo [--world bandit] [--sessions N] [--evals N] [--seed N] [--candidate-slots N] [--concept-budget N] [--min-support N] [--mi-abs N] [--mi-density N] [--admit-negative] [--save PATH]
dianoia session --world grid [--seed N] [--wseed N] [--episode N] [--steps N] [--mind PATH] [--save PATH] [--frozen]
dianoia live decide --world NAME --bits 1,4 --actions N [--mind PATH] [--step N] [--seed N] [--admit-negative]
dianoia live learn --world NAME --bits 1,4 --action I --actions N --reward R --mind PATH [--save PATH] [--terminal] [--admit-negative]
dianoia census --mind PATH [--bits N] [--concepts N]
dianoia worlds
```

Default demo world is `bandit`. Default sessions: bandit 20, sequence 30,
grid 30, ttt 40, chess 8. Default evals: 8. Default seed: 1.

A Rust agent can skip the process and call `dianoia::run_demo`. The
report fields match the demo keys. `DemoReport::lines` returns the same
stdout lines.

`--bits` is a comma-separated list of world-bit indexes in `0..447`.
`--actions` is the number of legal actions. `--action` is an index in
that range.

## Success

Exit code 0. Stdout is zero or more lines. Each line is a key, one space,
and a value. Split on the first space only.

Demo keys always present:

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

`live decide` prints `action`, `score`, `steps`, `concepts`, `identity`.
`live learn` prints `identity`, `steps`, and `concepts`, and `saved PATH`
when a mind file is written.

`session` prints `world`, `steps`, `reward`, `termination`,
`identity-before`, `identity-after`, and `concepts`, then one reason and
commitment line per step.

`census` prints `identity`, `seed`, `facets`, `concepts`, `steps`, then
one `facet` block with `bit` and `concept` lines.

`dianoia worlds` prints one `world NAME` line per world in this build:
`grid`, `bandit`, `sequence`, `ttt`, `chess`.

`--save PATH` on demo adds `saved PATH` after the measurement. The file is
a `DMND` mind, version 3. Version-2 files still load.

Do not parse stderr on success. Do not expect JSON from this binary.
`dianoia-dataset` from `dianoia-host` writes JSONL.

## Failure

Exit code 2. Stderr is one line. Stdout may be empty.
Unknown command: exit code 2. Stderr is the error line, then the usage lines.

Record the stderr line. Do not invent a demo score after a refusal.

| Stderr | Meaning |
|---|---|
| `unknown command "..."` | the first argument is not a known command |
| `unknown world "..."; known: ...` | `--world` is not `grid`, `bandit`, `sequence`, `ttt`, or `chess` |
| `evals must be at least 1` | demo `--evals` was 0 |
| `mind load failed: ...` | the mind path exists and is not a mind |
| `mind save failed: ...` | the mind file could not be written |
| `mind file missing: PATH` | `census` was given a path that does not exist |
| `no legal action` | `live decide` had no legal action, often because `--actions` was 0 or `--bits` was missing |
| `action out of range` | `live learn` `--action` is not in `0..actions` |
| `usage: dianoia live decide\|learn ...` | `live` was called without `decide` or `learn` |
| `usage: dianoia census --mind PATH` | `census` was called without `--mind` |
| `trace save failed: ...` | the live eligibility sidecar could not be written |

A missing mind file on `session` or `live` starts a blank mind. `census`
refuses a missing file.

## Invariants

- The same arguments and the same mind file produce the same stdout.
- Integers stay integers. Reward sums are integer sums over the frozen evals.
- `outcomes` is `positive-negative` counts from the trained facet.
- For chess, `outcomes 0-0` with a moved identity means the step count moved
  and no chess outcome was counted. That is not chess skill.
- The published chess demo stays on the start position. Current chess is
  not strong.
- The live command stores tag `index + 1` for both `decide` and `learn`.
  Tag 0 writes no action bits. The host still passes the printed action
  index.
- The live command and a closed grid eval use different tag maps. Live
  tags are `index + 1`. Closed `GridWorld` tags stay `1, 2, 4, 8`. Train
  and eval must use one map.
- When `--world` is `grid`, `bandit`, `sequence`, `ttt`, or `chess`, the
  live facet key is that closed world's own id.
- Negative-concept admission stays at the mind file's setting unless
  `--admit-negative` is present.
- `decide` records the observation, tag, count, and step on a sidecar
  beside the mind file. The sidecar is not part of the identity.
- Immediate `learn` keeps the per-step count. `learn --terminal` applies
  recency-weighted episode credit and clears the trace.
- `--frozen` disables learning. A frozen session leaves the identity where
  it was.
- Pass `--step` and advance it on a live loop. The default step is the
  mind's current step count.
- The demo is a demo. A higher trained sum is not a proof.

## Live loop

1. `live decide` prints `action`, `score`, `steps`, `concepts`, `identity`.
2. The host applies that action index.
3. `live learn` receives the same `--bits`, the chosen `--action`, the
   same `--actions`, and an integer `--reward` in `-99..=99`.
4. `learn` writes the mind back to `--mind` unless `--save` is set.

## Out of scope

JSON from the `dianoia` binary, language-model calls, search, a chess
engine, a mate curriculum as a default teacher, changing the published
chess demo off the start position, and treating `improved yes` as a proof
of skill. Separate tools and JSONL datasets belong to `dianoia-host`. The
mind alone belongs to `dianoia-core`. The example worlds belong to
`dianoia-worlds`.

## Does not prove

`improved yes` does not prove chess skill, sequence optimality, or that a
later host used the same tag map. A moved chess identity with
`outcomes 0-0` does not prove chess skill. Current chess is not strong.
The published chess demo stays on the start position. The demo is a demo.
It is not a proof.
