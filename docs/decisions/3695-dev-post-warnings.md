## #3695 - Haas below-step feed returns no feed word instead of blocking warnings in the dev `post` binary

**What was decided.** `assets/posts/haas.cps` returns `""` from `ff()` and `null`
from `fw()` when a stated feed rounds to zero in the output unit (or is
non-positive / non-finite), after logging the counted warning with `msg()` and
setting `feedRefused = true`. Motion, cycle, probe-result, and home-retract callbacks
(`onRapid`, `onLinear`, `onCircular`, `onCycle`, `onProbeMove`, `onProbeRetreat`,
`onProbeGuard`, `onProbeResult`, `retractHome`) stop emitting further motion or
work-offset updates once a feed is refused so no block runs at a prior modal feed,
from an unreached endpoint, with stale probe registers, or retracts Z through an
obstructed path. An absent feed (`null`/`undefined`) still returns `""` on non-cycle moves so modal feed omission
keeps working where permitted. `crates/post/src/bin/post.rs` is left unchanged so
its documented non-fatal warning behavior remains intact.

**Why.**

- Before this change, `ff()` in `haas.cps` called `msg(...)` and still returned
  `"0."`, so `fw()` wrote `F0.` into `out.program`. In-app posting discards
  `out.program` whenever `out.warnings` is non-empty, whereas the dev `post`
  binary writes `out.program` and logs counted warnings to stderr or `--log`.
- Returning `null` from `fw()` for a rejected stated feed eliminates `F0.` from
  both `engine::run_with` output and the dev `post` binary output, while also
  preventing refused moves or canned cycles from running at a stale modal feed.
- In `tapPitchHolds()`, `ff(v)` is cached in one local variable so a below-step
  G84 feed emits its warning once and still formats the diagnostic text.

**What was considered and dropped.**

- Blocking `crates/post/src/bin/post.rs` on all `out.warnings`: dropped because
  the CLI's documented contract (`bin/post.rs`, `docs/MACHINE-ONBOARDING.md`)
  and existing tests (`script_arcs/arc_start.rs`, `post_engine/vendor_mch_cli.rs`,
  and `recorded/` `.refusal` goldens) expect ordinary warnings to exit 0 and log
  rather than fail before writing output.
- Matching the Haas warning string in `crates/post/src/bin/post.rs` (like
  `is_unknown_arc_start_warning`): dropped because it couples the generic CLI
  binary to one script's warning text while leaving `F0.` in `engine::run_with`
  output.

**Cost to change later.** Low: one helper pair (`ff` / `fw`) in
`assets/posts/haas.cps` and the pins in
`crates/post/tests/script_dialects/haas_feed_decimal_point.rs` and
`crates/post/tests/script_dialects/haas_feed_refusal.rs`.
