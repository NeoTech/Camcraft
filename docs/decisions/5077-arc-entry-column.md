## #5077 - The bore-side arc entry starts over the material top on every level

**What was decided.** A contour's bore-side descent by the arc entry is
never "opened" (#2004). Each level's arc starts over the material's top,
as the first level's arc does. The helper `contour_step::column_opened`
holds the rule. `contour.rs` and `contour_avoid_emit.rs` call it.

**Why.** #4703 made the verifier read a sloped move at its shallower Z
over its span. It then found a real rapid into stock on `main`. On level
2 and below, the arc entry started at the level above. The tool rapided
down to that plane at the arc's start. The arc's start moves with its
drop, and the arc above passed that XY shallower than the plane. Thus
the rapid went into the uncut core (for example 2 mm in the
`vertical_arc_y` fixture). The old end-Z reading hid this. The verifier
is correct, and the generator was wrong.

**Considered and dropped.**

- Re-pin the tests to the new verdict. Dropped: the verdict is a true
  rapid into material. A re-pin would post it.
- Keep the arc's start at the level above and rapid only to the plunge
  height, then feed down. Dropped: that is an axial feed into the core,
  which is what the arc entry is there to avoid.
- Mark the column opened only where the arc's start lies on the ring
  that the level above cut (the X-aligned fixture). Dropped for this
  fix: it needs a footprint test of the earlier arc, and it only saves
  air time. The X-aligned case now also starts over the top.

**Cost to change later.** One function. A finer "opened" test can
replace the `arm != Arc` term without a change of the callers. The
recorded paths and `contour_bore_arc_entry.cl` then move again.
