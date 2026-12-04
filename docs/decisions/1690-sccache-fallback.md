## #1690 - The gate builds without sccache when its server does not answer

**Decided.** Before a gate cargo call that sccache would wrap (the gate sets
it, or the caller's `RUSTC_WRAPPER` is sccache), `cargo xtask gate` runs
`<sccache> rustc -vV` with a 30 s limit (`xtask/src/cache_probe.rs`). On a
non-zero exit or no answer, it prints one line ("compile cache: sccache does
not answer (...); this run builds without it") and gives that call and each
later call of the run an empty `RUSTC_WRAPPER`. Cargo reads an empty value as
"no wrapper", also over `CARGO_BUILD_RUSTC_WRAPPER` and the configuration.
`CAMCRAFT_NO_SCCACHE=1` now also removes an inherited sccache wrapper. A
wrapper that is not sccache (for example ccache) stays the caller's choice
and is not probed.

**Why.** The issue's "Done means" allows either fix: the runner keeps the
server alive, or the gate disables the wrapper on an sccache error. Only the
second is in the repository and covers each host: the fault also hit agent
builds on a shared host (2026-12-03, host m3), and a hung server stalls each
rustc client with no error at all. A build without the cache is slower but
correct; a dead cache must never fail or stall a gate.

**Limit of 30 s.** A cold server start takes a few seconds; a healthy probe
answers in well under one second. 30 s is long enough not to drop a slow but
live server, and short against the 15-minute stall watchdog.

**One failure turns the cache off for the run.** Later calls do not probe
again, so a hung server costs one 30 s wait per gate run, not one per step.
A healthy probe is not remembered: each call probes, so a server that dies in
the middle of a run (the first attempt of #1690) is caught at the next step.

**Dropped.**
- Retry the failed cargo step without the wrapper: the step's log would mix
  two builds, and a hang would first wait for the stall watchdog.
- `sccache --start-server` or a server restart from the gate: the server can
  belong to a different process or user (the M5 cause on the issue), and the
  gate must not stop a process that it did not start.
- Probe with `sccache --show-stats`: it does not go through the compile path
  that failed.

**Cost to change.** One module and its tests; the callers use
`exec::gate_cache_env` as before.
