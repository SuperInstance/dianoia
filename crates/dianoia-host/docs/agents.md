# dianoia-host agent contract

This crate ships the host binaries.

The `dianoia demo` command is a demo. It is not a proof.

## Call

```text
dianoia-session --world grid [--seed N] [--wseed N] [--steps N] [--mode exact|ternary] [--frozen] [--mind PATH] [--save PATH]
dianoia-dataset --world grid [--wseed N] [--sessions N] [--seed N] [--mode exact|ternary] [--mind PATH] [--save PATH] [--out PATH]
dianoia-census --mind PATH [--bits N] [--concepts N]
dianoia-bench --world grid [--train N] [--eval-every N] [--evals N] [--seed N] [--mode exact|ternary] [--timing-steps N]
dianoia-live decide --world NAME --bits 1,4 --actions N [--mind PATH] [--step N] [--seed N] [--admit-negative]
dianoia-live learn --world NAME --bits 1,4 --action I --actions N --reward R [--mind PATH] [--save PATH] [--terminal] [--admit-negative]
```

Library helpers: `world_by_name`, `load_mind`, `save_mind`,
`live_facet_id`, `load_live_traces`, `save_live_traces`.

Known worlds: `grid`, `bandit`, `sequence`, `ttt`, `chess`.

`dianoia-session` defaults: world `grid`, seed 1.
`dianoia-dataset` defaults: world `grid`, seed 7, wseed 1, sessions 20,
out `dataset.jsonl`.
`dianoia-census` defaults: bits 16, concepts 32. `--mind` is required.
`dianoia-bench` defaults: world `grid`, train 200, eval-every 40, evals
10, seed 1.

## Success

Exit code 0.

`dianoia-session` prints the transcript. `dianoia-dataset` writes JSONL.
`dianoia-census` prints the census. `dianoia-bench` prints `key value`
lines. `dianoia-live decide` prints `action`, `score`, `steps`,
`concepts`, `identity`. `dianoia-live learn` prints `identity`, `steps`,
and `concepts`.

A missing mind path on session, dataset, census, or live starts a blank
mind. `dianoia-census` still requires the `--mind` flag. The `dianoia
census` command refuses a missing file; `dianoia-census` loads a blank
mind when that path is absent.

## Failure

Exit code 2. Stderr is one line.

| Stderr | Meaning |
|---|---|
| `unknown world "..."; known: ...` | session or bench `--world` is not a known closed world |
| `mind load failed: ...` | session, dataset, or census could not load the mind |
| `cannot create PATH: ...` | dataset could not create the output file |
| `mind: ...` | `dianoia-live` could not load the mind |
| `usage: dianoia-census --mind PATH ...` | census was called without `--mind` |
| `no legal action` | live decide had no legal action |
| `action out of range` | live learn `--action` is not in `0..actions` |
| `usage: dianoia-live decide\|learn ...` | live was called without `decide` or `learn` |
| `save: ...` or `trace: ...` | live could not write the mind or sidecar |

Record the stderr line. Do not invent a transcript after a refusal.

## Invariants

- Mind files are `DMND` bytes, version 3. Version-2 files still load.
- The identity digest covers admitted evidence, not the candidate cache.
- Live tags are `index + 1`. Tag 0 writes no action bits.
- Closed `GridWorld` tags stay `1, 2, 4, 8`. Train and eval must use one
  map.
- Negative-concept admission stays off unless `--admit-negative` is
  present.
- Chess and ttt need no seed. Chess opens the start position.
- Use a known world name. Session and bench refuse an unknown world with
  exit 2.
- The published chess demo stays on the start position.
- Current chess is not strong.
- `--frozen` disables learning on `dianoia-session`.
- Bench timing prints are sitting measurements. Do not claim a rate from
  them.

## Out of scope

The plug-and-play `dianoia demo` command, language-model calls, search, a
chess engine, a mate curriculum as a default teacher, claiming a rate,
and treating a host transcript as a proof. The mind belongs to
`dianoia-core`. The example worlds belong to `dianoia-worlds`.

## Does not prove

A host transcript does not prove skill. A bench print does not prove a
rate. Current chess is not strong. The published chess demo stays on the
start position. The `dianoia` demo is a demo. It is not a proof.
