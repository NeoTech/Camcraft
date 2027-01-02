## #10520 - Standing-table gate reads poses from the quantized 0.001-degree stream letters

**What was decided.** `swing_pieces::angle_about_x` now reads the pose from
`x_tool_angle(axis_to_angles(axis).map(lattice_angle))` after checking that all
three components of `axis` are finite, instead of comparing `axis[0].abs()` to
`IN_PLANE` (`1e-6`). `IN_PLANE` stays for `differs` in `short_about_x` (conservative).

**Why.** The CNC stream (`cnc::serialize`) rounds every rotary letter to
`0.001` degrees (`lattice_angle`) before any post script receives it. Post
scripts that write A alone (`haas.cps`, `tormach.cps`, `linuxcnc.cps`,
`rotary_a.rs`) check `toolAngle(a, b, c)` on those rounded letters, matching
`camcraft_cl::cl::pose::x_tool_angle`. A pose past A 90 with an X part between
`1e-6` and ~`4.36e-6` at A 120 (up to `~8.72e-6` at A 90 or A 180) rounded onto
the YZ plane and was accepted by saved pre-#9901 scripts, while
`angle_about_x` returned `None`. As a result `each_way_about_x` and
`tilted_retract_standing::way_of` skipped the pose and the job posted through
a clamp with no message.

Reading `angle_about_x` via `x_tool_angle(axis_to_angles(axis).map(lattice_angle))`
makes the gate agree with the post script on every pose (both accepted and
refused) across all angles, including the pole (A 90) and A 180, with zero gap.
Checking `axis.iter().all(|v| v.is_finite())` first prevents `lattice_angle`'s
saturating `as i64` cast from turning `NaN` into `0.0`.

**Considered and dropped.**

- Raising `IN_PLANE` to `8.7e-6` (matching `midpose::IN_PLANE`): leaves a tiny
  gap at A 90 where `sin(0.0005 deg)` is `8.7266e-6`, and falsely reads poses
  at A 120 with X between `4.37e-6` and `8.7e-6` that the script itself refuses
  with `cannot reach it`.
- Guarding only `each_way_about_x`: `tilted_retract_standing::way_of`,
  `fixture_lean_line::a_alone`, `fixture_posted_turn::words`, and
  `short_about_x` all rely on `angle_about_x` to decide whether a post that
  writes A alone accepts a pose.

**Cost to change later.** Low: one function in `crates/app/src/swing_pieces.rs`.
Note: `docs/decisions/10156-standing-table-way.md` is left untouched here; its
text updates belong to `#10521`.
