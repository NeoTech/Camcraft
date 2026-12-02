## #4755 - Crease and Geodesic keep the programmed floor exactly

**Decided.** The resting tests of the crease pair (`crease::rests`, used
by Corner and Pencil) and of Geodesic (`geodesic::resting`) keep the tip
at or above `bottom_z` to the float skin `TOUCH_EPS` (1e-7) only. The
rule is one helper in `finishing3d/params.rs` (`below_floor`). A center
whose tip goes below the floor does not rest, so the pass has no point
there: the pass is cut short, not moved.

Top follows `docs/decisions/4973-crease-top.md`: a tip may stand up to
`tolerance` over `top_z`. The helper `above_ceiling` holds that rule for
the crease pair and Geodesic.

**Why.** The raster's `support_at` already keeps the floor at
`TOUCH_EPS`, and the pencil header says nothing cuts below `bottom_z`.
The tolerance is the currency of the surface fit (how near a facet may
come to the ball). It is not slack on a depth that the user programmed.
Before the fix, a crease or a pad up to `tolerance` under Bottom was cut.
A tip below Bottom can hit a fixture or a floor the user protects.

**Open point for the maintainers.** The floor rule and the Top rule now
differ on purpose: the floor is exact, Top has `tolerance` of slack.
#4973 (merged in 43a6a62aa) chose the Top slack while this PR was in
review. Slack over Top is air, not a bite, so this PR keeps that
recorded decision and does not override it. Make Top exact too only if
the maintainers decide so.

**Dropped.**
- Clamp the tip up to `bottom_z`. The clamped center no longer touches the
  surface, so the point is not a resting reading. The raster also refuses
  such a point; it does not clamp it.
- An exact Top. The first head of this PR had it; it conflicted with the
  merged #4973 decision (see the open point above).

**Cost to change later.** One constant in each of two helpers.
