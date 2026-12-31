# dianoia-host

Host tools for the dianoia mind.

```sh
cargo install dianoia-host
dianoia-session --world grid --seed 1
dianoia-dataset --world sequence --sessions 40 --out dataset.jsonl
dianoia-census --mind mind.dmnd
dianoia-bench --world bandit --train 20 --eval-every 20 --evals 8
dianoia-live decide --world tutorial --bits 3,6 --actions 4 --mind mind.dmnd
dianoia-live learn --world tutorial --bits 3,6 --action 0 --actions 4 --reward 8 --mind mind.dmnd
```

`dianoia-session` prints the full transcript. `dianoia-dataset` writes one
JSONL row per step. `dianoia-bench` prints the learning curve and a timing.
`dianoia-live` decides now and counts the outcome later. Live tags are
`index + 1`. Negative-concept admission stays off unless
`--admit-negative` is present. `learn --terminal` credits the live
eligibility trace. A closed-world `--world` name uses that world's facet
key.

The single command `dianoia`, from the `dianoia` crate, is the shorter
proof: it trains a blank mind and prints the score before and after.
Use this crate when you want the separate tools.
