## #4852 - A joined level between the wall ring and two lobes

Decided unattended by the issue worker (effort:high), 2026-11-30, on
`side/path-kernel`. The maintainer can change it.

**What was decided.** The engagement law of the Offset rings spiral
(`crates/pathkernel/src/load/spiral_law.rs`, `law_depths`) adds one level
when the first level in from the wall is in two or more pieces (two lobes).
The new level (`joined_depth`) stands at half the depth of that first
level, and at most at three quarters of the depth where the area splits
(found by bisection), so it is one piece. The walk is not changed: the
joined level is the one child of the wall ring, the lobes are spirals of
their own below it, and the spiral of the joined level ends on the seam of
the wall ring, as at the loads where the law's own levels have a joined
level (0.1 to 0.3, 0.4, 0.5).

This changes item 6 of `4714-spiral-continuity.md` ("the last lobe's spiral
links to the wall ring as before"): no lobe spiral links to the wall ring
now. The spiral law of `3933-kernel-offset-rings-spiral.md` (the spiral ends
on the seam of the wall ring, the join has no length) now holds on the two
lobes at each load of the sweep.

**Why.** The two steps (wall to joined level, joined level to the lobes)
are each less than the first step of the law, so they hold the load. The
joined level is a cut, so the load control (L6) reads it. The stay link of
1.4 mm and 1.6 mm through the band of the wall ring is gone.

**Readings** (two lobes and a neck, tool radius 2, ring step 2, stock box
80 x 50; spiral end to wall seam):

| Load | Before | After | Levels before -> after |
|---|---|---|---|
| 0.35 | 1.40 mm (stay link) | 0.000 mm | depths 0, 1.4, 2.8, ... -> 0, 0.7, 1.4, 2.8, ... |
| 0.45 | 1.60 mm (stay link) | 0.000 mm | depths 0, 1.6, 3.4, ... -> 0, 0.75, 1.6, 3.4, ... |
| 0.4 | 0.000 mm | 0.000 mm | unchanged (the law already has a joined level at 0.6) |

**Dropped.**
- One revolution from the last lobe into the whole wall ring: tried in
  #4714, it crosses itself over the other lobe.
- A straight cut from the lobe end onto the wall seam: it moves ae straight
  into the band of the wall ring, a contact angle near 145 degrees at the
  load 0.35, far above the load.
- A wall seam set at the lobe end: the gap is the step of the law (the lobe
  level stands one step in from the wall), so no wall vertex is on it.

**Cost to change.** The insert is one guarded block at the end of
`law_depths`. Removing it brings back the stay links at 0.35 and 0.45, and
the pins `k3_lobe_join` (`camcraft-motion`, `kernel_laws`) and the lobe
sweep of `load_spiral.rs` fail.
