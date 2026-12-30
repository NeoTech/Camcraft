## #9911 - Wear compensation on short straight-then-arc leads, tangent true-up, and sliver cleanup

**What was decided:**

1. Under `Compensation::Wear`, closed and open 2D contours accept `Lead::Arc` when paired with a straight extension (`ext_in` / `ext_out`) and an arc lead radius each of at least `min(0.25 mm, tool_radius)` (`WEAR_LEAD_MIN = 0.25 mm`, capped by tool radius). `G41`/`G42` engages on the straight extension before the lead-in arc and `G40` cancels on the straight extension after the lead-out arc.
2. On closed contours, `push_wear_arcs` also enforces that the uncompensated plunge point (`m_in.from`, before G41/G42) and cancel endpoint (`m_out.to`, after G40) both stand strictly on the legal air side of `band.center` by at least `min(0.25 mm, tool_radius)`, preventing positive wear registers from marking an opposite bore or pocket wall. Every posted closed wear arc-lead path records a deduplicated toolpath note stating the tightest limiting margin across straight engage/cancel length, lead arc radii, and G40 wall stand (`keep |D| strictly below <limit>`).
3. Closed contours allow `overlap > 0` under wear compensation only when both ends use wear arc leads (`wear_arcs == (true, true)`), because the cancel move leaves past the lead-out arc rather than from the ring seam.
4. Newly enabled wear spans (closed contours with a wear arc lead on either end, and open contours with a short `< tool_radius` wear arc extension) run a bounded two-pass cleanup (`contour_comp_clean::without_slivers_min` + `contour_comp_true::true_up`) before building `CompSpan`, using a `0.254 mm` (0.010 in) wear-sliver bound and the operation fit tolerance (`1.5 * tol + 1e-4` mm). Flanking lead arcs are included as pinned ends in `without_slivers_min` so micron stubs beside a lead arc (such as at a picked corner seam) are removed while preserving lead-arc feed rates and at least one wall block. Unproved joins and real corners stay unchanged, the span's outer endpoints never move, and `true_up_wear` falls back to the raw centre moves if snapping would shorten either straight engage/cancel block below its minimum, shrink a lead arc below `min(0.25 mm, tool_radius)`, or regress arc radius accuracy.
5. `crates/gcode/src/comp_offset.rs` scales its smooth-join angular threshold with curvature as `(4e-3 * max(|k_a|, |k_b|)).clamp(1e-3, 0.02)` rad, gated by `len(sub(a.end, b.start)) <= 4e-3` mm so full-radius Control compensation on small outside arcs never skips a corner roll or inside intersection.
6. `Compensation::Control` keeps its full-radius straight lead law unchanged, and ALL existing wear paths that `main` already posts (closed `Perpendicular` wear, and open `Perpendicular`, `Linear`, `Tangential`, and full-radius `Arc` wear) remain byte-identical with zero stamp change needed.

**Why:**

- A wear register holds only a small wear delta (a few hundredths of a millimetre), not the full cutter radius. Requiring a full-radius straight lead makes wear compensation impossible inside bores and pockets little wider than the cutter (such as an 8.0 mm bore cut with a 6.0 mm end mill).
- Requiring the straight extension, lead arc radius, and uncompensated G40 wall stand to all meet `min(0.25 mm, tool_radius)` guarantees that every posted path accepts wear deltas strictly below `min(0.25 mm, tool_radius)` without control entry/arc-radius alarms (LinuxCNC/PathPilot/Haas alarm 367) and without marking an opposite bore wall under positive wear.
- Capping `WEAR_LEAD_MIN` at `tool_radius` ensures micro end mills (`tool_diameter < 0.5 mm`) never face a stricter straight-lead minimum under wear than under control compensation.
- Including flanking lead arcs as pinned boundary blocks in `without_slivers_min` eliminates 4-6 um seam stubs that `on_tangents` could leave beside a lead-out arc at a picked corner, which otherwise reverse under large wear values on arc-rolling controls.
- Keeping existing open-contour wear spans (Perpendicular, Linear, Tangential, full-radius Arc) on the verbatim centre walk preserves byte-identical posted output for all existing saved projects without requiring a stamp salt.
- Four-decimal inch NC rounding shifts small lead-arc endpoints and centres by up to ~0.004 mm, which turns a tangent join on a 0.3-0.4 mm arc by up to ~0.01 rad (above the fixed `1e-3` rad threshold). Curvature scaling preserves `1e-3` rad for lines and large arcs (`r >= 4 mm`) and caps smooth tolerance at `0.02` rad (~1.15 deg) so real corners stay corners.

**Considered and dropped:**

- Lowering the straight-lead threshold under `Compensation::Control` too: dropped because a Control register holds the full cutter radius, so the control must ramp one full radius on the engage and cancel blocks.
- Applying sliver cleanup to existing uncompensated, `Perpendicular`, or open full-radius wear paths: dropped so all existing posted paths and toolpath goldens stay byte-identical.
- Adding a new composite `Lead` enum variant (tracked separately in #7486): dropped from this change to keep the PR focused on using existing `Lead::Arc` + `ext_in`/`ext_out` under wear compensation.

**Cost to change later:**

- `WEAR_LEAD_MIN`, `WEAR_MOST`, `WORD_EPS`, and `TANGENT_MAX` are isolated named constants in `contour_comp_wear.rs`, `contour_comp_clean.rs`, and `comp_offset.rs`. Adjusting any bound or extending cleanup to additional lead shapes is local to those modules and their tests.
