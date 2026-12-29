## #9911 - Wear compensation on short straight-then-arc leads, tangent true-up, and sliver cleanup

**What was decided:**

1. Under `Compensation::Wear`, closed and open 2D contours accept `Lead::Arc` when paired with a straight extension (`ext_in` / `ext_out`) of at least `min(0.25 mm, tool_radius)`. `G41`/`G42` engages on the straight extension before the lead-in arc and `G40` cancels on the straight extension after the lead-out arc.
2. Closed contours allow `overlap > 0` under wear compensation only when both ends use wear arc leads (`wear_arcs == (true, true)`), because the cancel move leaves past the lead-out arc rather than from the ring seam.
3. Wear spans entered or left by an arc (and open-contour wear spans) run a bounded two-pass cleanup (`contour_comp_clean::without_slivers` + `contour_comp_true::true_up`) before building `CompSpan`, using a `0.254 mm` (0.010 in) wear-sliver bound and the operation fit tolerance (`1.5 * tol + 1e-4` mm). Unproved joins and real corners stay unchanged, the span's outer endpoints never move, and `true_up_wear` falls back to the raw centre moves if snapping a join would shorten either straight engage/cancel block below its required minimum.
4. `crates/gcode/src/comp_offset.rs` scales its smooth-join angular threshold with curvature as `(4e-3 * max(|k_a|, |k_b|)).clamp(1e-3, 0.02)` rad, gated by `len(sub(a.end, b.start)) <= 4e-3` mm so full-radius Control compensation on small outside arcs never skips a corner roll or inside intersection.
5. `Compensation::Control` keeps its full-radius straight lead law unchanged, and existing `Perpendicular` closed-contour wear spans remain unchanged.

**Why:**

- A wear register holds only a small wear delta (a few hundredths of a millimetre), not the full cutter radius. Requiring a full-radius straight lead makes wear compensation impossible inside bores and pockets little wider than the cutter (such as an 8.0 mm bore cut with a 6.0 mm end mill).
- Capping `WEAR_LEAD_MIN` at `tool_radius` ensures micro end mills (`tool_diameter < 0.5 mm`) never face a stricter straight-lead minimum under wear than under control compensation.
- Tolerance-bounded arc fitting leaves small tangent angle discontinuities and short corner chords that do not affect uncompensated paths, but reverse or miss under a non-zero wear register on the control. Cleaning only proved blocks within fit tolerance prevents false gouge alarms without distorting part geometry.
- Four-decimal inch NC rounding shifts small lead-arc endpoints and centres by up to ~0.004 mm, which turns a tangent join on a 0.3-0.4 mm arc by up to ~0.01 rad (above the fixed `1e-3` rad threshold). Curvature scaling preserves `1e-3` rad for lines and large arcs (`r >= 4 mm`) and caps smooth tolerance at `0.02` rad (~1.15 deg) so real corners stay corners.

**Considered and dropped:**

- Lowering the straight-lead threshold under `Compensation::Control` too: dropped because a Control register holds the full cutter radius, so the control must ramp one full radius on the engage and cancel blocks.
- Applying sliver cleanup to uncompensated or `Perpendicular` wear paths: dropped so existing toolpath goldens and `Perpendicular` wear behaviour stay byte-identical.
- Adding a new composite `Lead` enum variant (tracked separately in #7486): dropped from this change to keep the PR focused on using existing `Lead::Arc` + `ext_in`/`ext_out` under wear compensation.

**Cost to change later:**

- `WEAR_LEAD_MIN`, `WEAR_MOST`, `WORD_EPS`, and `TANGENT_MAX` are isolated named constants in `contour_comp_wear.rs`, `contour_comp_clean.rs`, and `comp_offset.rs`. Adjusting any bound or extending cleanup to additional lead shapes is local to those modules and their tests.
