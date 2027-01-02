## #9883 - Fanuc and Doosan DNM back out along the tool before Z home and head unwind

**What was decided**

- `assets/posts/fanuc.cps` and `assets/posts/doosan-dnm.cps` declare
  `tiltedExitAlongTool = true`. When a section ends with `G43.4` (`tcpmOn`) on
  a head (or unstated) rotary tilted past 90 degrees and the stream carries
  `PARAM TiltedExitDistance` (mm), the post writes:
  1. `G00 X.. Y.. Z..` out along the tool axis (`Rz(C) Ry(B) Rx(A) Z`, captured
     before `chainAngles` overwrites pose letters) by that distance, after
     checking the endpoint (in program coordinates) against `machine.travel`.
  2. `G49` to cancel TCPM and length offset.
  3. Z home (`G91 G28 Z0` or `G53 G00 Z<safeRetractZ>`, as `safeRetract` says).
  4. `G90` (in `G28` mode) and the held rotaries back to zero (`G00 B0.`,
     with `M11`/`M10` for a turning A on Doosan), then `G91 G28 X0 Y0` at
     program end in `G28` mode.
- The snapshot (`pendingExit`) is taken in `endPreamble()` before the next
  section's `onParameter` calls can overwrite `orgX/Y/Z`, `coolantOp`, or
  `TiltedExitDistance`, and consumed at the first exit site (`afterOp`,
  `retractBeforeChange`, `uprightAfterTilt`, or `uprightAtEnd`).
- If the exit endpoint leaves any stated `machine.travel.{X,Y,Z}` bound, the
  post refuses by name via `message()` (`"tilted retract along tool axis ...
  outside the machine's stated <axis> travel ..."`), skipping `G49` / `G28` /
  `G53` and writing no NC file.
- `operation::tilted_retract` trusts `tiltedExitAlongTool = true` only for the
  exact shipped bytes of `fanuc.cps` and `doosan-dnm.cps` (compile-time SHA-256
  digests, matching #5769/#6078). An edited copy or any other post keeps the
  strict #9847 straight-up hold.
- **Distance calculation (`operation::tilted_retract::exit`):** when the
  straight way up meets metal or a fixture on a trusted post and the head is
  past 90 degrees, `safe_distance` searches `(0, size]` (where `size` is the
  obstacle bounding-box diagonal) for the shortest distance where both:
  - the tool-axis move from `tip` to `tip + d * axis` (including spindle nose,
    via `WayOut::meets_at`) clears the finished part and fixtures, and
  - the straight-up move from `tip + d * axis` clears the part, standing stock,
    and fixtures.
  It refines by bisection and rounds up with a 1 mm margin (verified clear).
- **Only held tilting-head programs change:** plain 3-axis jobs, tilting
  tables (`turnsPart: true`), heads at 90 degrees or less, and jobs whose
  straight way up is already clear receive no `TiltedExitDistance` and emit
  byte-identical programs.

**Why**

- A standalone `.cps` script has no part, stock, or fixture geometry, so it
  cannot determine how far along the tool axis clears the straight way up.
- Computing and verifying the two-step exit in `operation::tilted_retract`
  keeps the Prime Directive intact: if no safe distance exists within the
  work's size (e.g. near 180 degrees or an obstruction behind the tool), the
  job stays held by #9847.
- Checking `machine.travel` in the post ensures even standalone stream posts
  refuse an over-travel exit by name.
- Restricting the move to jobs past 90 degrees whose straight way up would
  collide avoids churning unaffected goldens and satisfies the control cases.

**Considered and dropped**

- **Retracting to the end of machine travel.** Unnecessarily long (hundreds of
  millimetres), risks approaching soft limits, and cannot distinguish a safe
  required distance from a travel refusal.
- **Changing every tilted-head program past 90 degrees.** Breaks existing
  clear programs (`over_top`, `a_larger_clearance_posts`, etc.) without a
  geometry-based exit distance.
- **Using `G01` instead of `G00` for the tool-axis retract.** `fanuc.cps` and
  `doosan-dnm.cps` use `G00` for all non-cutting positioning moves, and a
  section ending on a rapid has no guaranteed feed rate. On a real Fanuc
  control with `G43.4`, confirm linear rapid interpolation (parameter 1401#1
  LRP) or set rapid mode appropriately.
- **Checking linear travel only in `tilted_retract`.** Keeping the check in
  the post script names the exact axis, target coordinate, and stated travel
  bounds, matching `grbl-laser.cps`, `waterjet-iso.cps`, and `trunnion_ik.rs`.

**Cost to change later**

Low. Adding another shipped post requires declaring `tiltedExitAlongTool = true`,
implementing the `emitTiltedExit` call before `G49`/retract, and listing its
digest in `SHIPPED_TILTED_EXIT_DIGESTS`.

**Interaction with #9727**

On the default-height `ISSUE` and `LOWER` jobs of #9847, `tilted_retract` is
now cleared by the safe tool-axis exit; the separate entry-turn law #9727
(`head_turn_hit`) still holds those default heights until the clearance height
clears the initial head turn. #9883 does not weaken #9727.
