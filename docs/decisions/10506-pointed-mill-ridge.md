## #10506 - Extend `verify::peak` to sharp point cones (`tip_angle`)

**Decided.**
1. Extract `End` (with `Shape::Round` and `Shape::Cone`), `nearest`, and `place` from `crates/sim/src/verify/peak.rs` into `crates/sim/src/verify/peak_end.rs`, keeping both files under the 400-line limit.
2. Accept sharp point cones in `End::of` when `outline`, `undercut`, and `pilot` are absent, `radius > 0` and finite, `0 < tip_angle < 180`, `!is_flat_drill_angle(tip_angle)`, and the full cone height `radius / tan(tip_angle / 2)` is finite, positive, and `<= flute_len`. `Shape::Round` checks remain unchanged.
3. Raise the ternary search iterations in `End::lowest` from `24` to `36` so sloped segments on steep cones converge under `5e-7` of the segment span (still within `SURE = 1e-6` on usual cutters).
4. Add the scoped salt `pointed-end-peak-10506` (`crates/app/src/operation/stamp_10506.rs`) for `Drill`, `SpotDrill`, and sharp `Taper` tools under the stock top, mirroring `stamp_9658`. Existing flat, ball, bull-nose, flat-bottom drill, and non-sharp taper stamps do not move.

**Why.**
- `Shape::Cone` has `lift(rho) = min(rho / tan(tip_angle / 2), height)`, which is non-decreasing and convex, just like `Shape::Round`. Thus `End::lowest`, `End::retraces`, `Peaks::clears`, `Peaks::stands`, and `Peaks::hit` carry the same proof and only add findings where metal is certain.
- Using `self.end.height()` (equal to `corner` for `Round` and `radius / tan_half` for `Cone`) keeps the `highest` early-out sound for both shapes.
- Adding a separate salt avoids churning any #9658 ball/bull-nose stamps.

**Dropped / Deferred (needs separate decision).**
- **`ToolKind::EndMill` with non-zero `tip_angle` (the Circular job in #10506).** In the current repository, `tip_angle` on `EndMill` is documented as inert across `crates/tools/src/tool_sanity.rs`, `crates/tools/src/tools.rs` (`Tool::profile`), `crates/sim/src/verify/probe.rs` (`Cutter::of`), `crates/app/src/stock_sim_plan.rs`, `crates/app/src/operation/stamp_tool.rs`, `crates/sim/src/verify/dive_proof.rs`, and `crates/sim/tests/fixture_laws/sim_bundle_tools.rs`, and `Circular` refuses `ToolKind::Taper` (`tool_law::FLAT_MILLS`). Changing `Cutter::of` alone would contradict those six other modules and would silently change tool geometry semantics. Whether `ToolKind::EndMill` should refuse a non-zero `tip_angle` or honor it everywhere is left for a maintainer decision.
- **Tapered end mills with ball or flat tips (`Outline`).** All operation doors currently refuse non-sharp tapers via `taper::is_unread_tip`, and `Outline` does not carry `TaperTip` convexity metadata separately from arbitrary concave `FormMill` profiles.
- **Point cones taller than `flute_len`.** Left silent, matching #9658's boundary for corners taller than `flute_len`.

**Cost of a change.** Small: one split helper (`peak_end.rs`), targeted updates to `peak.rs`, one scoped salt (`stamp_10506.rs` plus two wiring lines), and pinning tests in `sideways_rapids.rs` and `slot_rapids.rs`.
