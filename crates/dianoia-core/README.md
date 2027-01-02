# dianoia-core

The domain-blind mind: observation bits, evidence counters, discovered
concepts, a deterministic grid-argmax policy, a closed reason grammar,
room-compatible commitments, and one evolving identity.

This crate is `no_std` + `alloc`. It has no worlds and no files. Depend on
it when the mind is the only piece you need.

```toml
[dependencies]
dianoia-core = "0.3.1"
```

Implement `dianoia_core::World`, then call `run_session`. For one decision
now and one outcome later, use `dianoia_core::live`.

The all-in-one crate `dianoia` wraps this mind with the example worlds and
a demo command. The demo is a demo. It is not a proof. The longer guide
for this crate is `docs/guide.md`. `docs/agents.md` is the call contract.
