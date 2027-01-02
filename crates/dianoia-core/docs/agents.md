# dianoia-core agent contract

This crate is the mind library.

## Call

- `Mind::blank(seed) -> Mind`
- `Mind::encode(&self) -> Vec<u8>`
- `Mind::decode(bytes) -> Result<Mind, DecodeError>`
- `Mind::identity_hex(&self) -> String`
- `run_session(world, mind, cfg) -> SessionReport`
- `live::decide(mind, world, obs, tags, step) -> Option<(u16, i64)>`
- `live::learn(mind, world, obs, tag, action_count, reward)`
- `live::learn_terminal(mind, traces, id, world, reward)`
- `LiveTraces::new()`

The caller implements `World`. Observation bits are `0..447`. Reward is
`-99..=99`. Action tags must not be 0.

## Success

`run_session` returns a `SessionReport` with steps, reward, termination,
identity before and after, and concepts after.

`decide` returns `Some((action_index, score))`. The index is into `tags`.

`encode` returns `DMND` bytes, version 3. Version-2 files still decode.
The identity digest covers admitted evidence, not the candidate cache.

## Failure

`Mind::decode` returns `Err` when the bytes are not a mind.

`decide` returns `None` when `tags` is empty or longer than `u16::MAX`.

Record the refusal. Do not invent an action index after `None`.

## Invariants

- The mind is integer-only and deterministic.
- The same seed, world, and steps replay the same transcript and identity.
- A conjunction is admitted once. A second copy is refused.
- Negative-concept admission is off unless the caller turns it on.
- Tag 0 writes no action bits.
- `learn` counts the chosen tag, not the action index.
- The live trace is host state. It is not part of the identity.
- The identity digest covers admitted evidence.

## Out of scope

World implementations, mind-file I/O, CLI parsing, JSONL datasets, the
`dianoia demo` command, language-model calls, and search. Example worlds
belong to `dianoia-worlds`. Host tools belong to `dianoia-host`. The
plug-and-play demo belongs to `dianoia`.

## Does not prove

A changed identity does not prove skill. A completed session does not
prove that the observation bits named the right distinctions. The demo
in the `dianoia` crate is a demo. It is not a proof.
