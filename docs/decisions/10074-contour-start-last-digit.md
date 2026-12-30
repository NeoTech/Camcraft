## #10074 - The ring past a free end is read a micron inward

**What was decided.** On a part that is not a shape of revolution, the first and the
last ring of a Rotary Contour stand one ball radius past a free end. A ball there only
touches the end, and rounding decides which edges of that end it meets. So the ring was
cut into pieces, and the path started at the first piece. The radial drop of such a ring
is now read 0.001 mm inward of the ring (`RadialDrop::within_ends`). The ring itself
stays at its station. The ball is then pushed out from the facets as before, and the
sweep of each move is proved as before.

**Why 0.001 mm.** It is over the last digit of a mesh in single precision (0.00006 mm at
1 m) and under each usual tolerance. At a tolerance under 0.001 mm the ball of the end
ring can stand up to 0.001 mm off the edge of the end. That is on the safe side.

**What changes in a program.** Only the first and the last ring at a free end. They are
whole now, so the path starts at the seam (angle 0), as each other closed ring does. The
depth that the note gives for stock left at a thin end is read at the same place. Before,
it could be read off a line inside the end face.

**Stamp salt.** Each stored Rotary Contour reads Stale one time. A part of revolution
does not change, because a different planner makes its path. But whether the part is one
is known only after a read of the whole model, and the stamp does not do that read.

**Dropped.**

- The rings themselves a little inward: it moves each posted X station.
- A tolerance for a last touch in the radial drop: it changes each kind that uses the
  drop.

**Not covered.**

- A ring in the middle of a part that stands exactly one ball radius from a shoulder
  square to the axis has the same last touch.
- The second job of the issue, a round bar of radius 103.9 mm, stays as it is: a part of
  revolution goes to the waterline planner. With the points moved by the last digit of
  single precision, 19 of 24 meshes start at A0 and 5 at A0.046. The first turn was held
  in all 24.
