## #10458 - Form-mill outline cut lift in `verify::peak`

**Decided.**
1. Keep `Cutter::lift_at` and `Rest` unchanged, matching the #9658 decision (`docs/decisions/9658-bull-nose-peak-rapid.md`). Issue #10458 was filed against an earlier head of #9739 that used `probe_lift.rs` and `cut_read.rs`; on current `main`, the peak check lives in `crates/sim/src/verify/peak.rs` and only adds findings after all existing reads pass.
2. Extend `verify::peak` with `crates/sim/src/verify/peak_outline.rs` (`End::Outline`) for meridian cutters (`FormMill` and flat/ball-tip `Taper`) without a pilot band (`pilot_top() == 0.0`).
3. Give cuts and rapids separate lifts on an outline:
   - `cut_lift(rho)` reads the `Bound::Outer` atoms (lower bound on true height) and returns `flute_len` (top of the flutes) past the end of the drawn outline up to `radius`.
   - `rapid_low_lift(rho)` (for pruning squares) reads `Bound::Outer` and returns `0.0` past the end of the outline, matching `Cutter::lift_at`.
   - `rapid_high_lift(rho)` (for convicting a point) reads `Bound::Inner` and returns `None` past the end of the inner outline so no steel is invented where the outline ended.
4. For sloped moves on arbitrary (possibly non-convex) monotone outlines, `lowest_lower` bounds each of 64 subintervals from below and `lowest_sample` evaluates actual candidate points; level and vertical moves stay exact at the closest point. `retraces` returns `false` for `End::Outline`.

**Why.** On `main`, `Round::of` excluded `cutter.outline`, so flat cuts of a form mill missed peaks between passes for both `short` (outline ending 0.3 um inside radius, allowed by `form_mill::AGREE`) and `even` (outline ending at radius). Returning `0.0` past the end of a short outline drops the square holding the peak; returning `flute_len` for cuts keeps the square while leaving rapid lifts conservative.

**Dropped.**
- Lowering `Cutter::lift_at` or changing `Rest` (would weaken rapid safety at the rim and undo #9658's additive-only structure).
- Including outlines with a non-cutting pilot band (`pilot_top() > 0.0`) or `retraces` with non-zero offset (not proven for arbitrary non-convex profiles).

**Cost of a change.** Small: one sibling module `peak_outline.rs`, one `End` enum dispatch in `peak.rs`, and `pub(in crate::verify)` visibility on `Outline::{bound_atoms,fits,pilot_top}` and `rise_to`.
