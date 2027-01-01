# dianoia-host guide

`dianoia-host` is the std side: mind files, world names, and the separate
binaries.

```sh
cargo install dianoia-host
dianoia-session --world grid --seed 1 --save mind.dmnd
dianoia-dataset --world sequence --sessions 40 --out dataset.jsonl --save mind.dmnd
dianoia-census --mind mind.dmnd
dianoia-bench --world bandit --train 20 --eval-every 20 --evals 8
dianoia-live decide --world tutorial --bits 3,6 --actions 4 --mind live.dmnd
```

Use the host binaries when you want the full session transcript, a JSONL
row for every step, or the bench table. Use `dianoia` when you want one
command and the before-and-after demo. The demo is a demo. It is not a
proof.

## Binaries

| Binary | Job |
|---|---|
| `dianoia-session` | one episode, full transcript |
| `dianoia-dataset` | one JSONL row per decided step |
| `dianoia-census` | bits and concepts in a mind file |
| `dianoia-bench` | learning-curve table and optional timing print |
| `dianoia-live` | decide now, learn later |

A missing mind path starts a blank mind. A file that is not a mind is an
error. Mind files are `DMND` bytes, version 3. Version-2 files still load.

`dianoia-census` requires `--mind PATH`. Defaults are `--bits 16` and
`--concepts 32`. The `dianoia census` command in the `dianoia` crate uses
`--bits 8` and `--concepts 8`, and it refuses a missing mind file.
`dianoia-census` loads a blank mind when the `--mind` path is absent.

Live tags are `index + 1`. Negative-concept admission stays off unless
`--admit-negative` is present. `learn --terminal` credits the live
eligibility trace.

Chess sessions open `ChessWorld::new`, which starts from the start
position. The published chess demo stays on that start position. Current
chess is not strong.

Bench prints a learning-curve table. Those printed timings are sitting
measurements. They are not a claimed rate.

## Does not prove

A host transcript does not prove skill. A bench print is not a claimed
rate. Current chess is not strong. The published chess demo stays on the
start position.
