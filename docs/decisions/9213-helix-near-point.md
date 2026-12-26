## #9213 - A helix goes through one near point on each turn

**What was decided.** `helix_about` closes each turn on the start `xy` as it is.
Before, only the first and the last turn did. The turns between them closed on
`xy` snapped to the 1e-6 mm lattice.

**Why.** Where the helix cannot close on the lead-in, it takes the widest room
of the floor. That centre is the centroid of a triangle, so in a hole that is
turned the start is off the lattice (Y -1.108438666666667 in the issue's hole).
The half turns of one circle then began up to 0.5 micron apart, and their
chords crossed. The helix of the next level goes down on the same circle, so
the crossing law refused its start over the floor above. It was fed straight
down to that floor first. That floor is the steep last turn of the helix above,
and the next turn cut more than one stepdown. The doc comment of `helix_about`
already said that the near points are `xy` exactly.

**Dropped.**

- To snap the start in `helix_onto`. The start is the lead-in's own point, so a
  snapped one asks for a link move of less than a micron. The other callers of
  `helix_about` keep the fault.
- To widen the touch distance of the crossing law (1e-9 mm). The verifier uses
  the same distance, and a wider one can hide a crossing that is real.

**Saved projects.** The scoped salt `stamp_9213` takes the scope of
`stamp_9163`: a bore-side 2D Contour whose later levels go down by a helix. Its
cache reads Stale once. The other operations that fly a helix keep their stamp:
their near points move by 0.5 micron at most, and no deep cut is known there.

**Limit.** A helix that really crosses an earlier entry is still fed straight
down to the plane above, and starts on that steep floor (#8658, #8924).

**Cost to change later.** Low: one line in `entry.rs`.
