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

**What changes in a program.** The first and the last ring at a free end are whole now, so
the path starts at the seam (angle 0), as each other closed ring does. What else changes
depends on the end:

- Where the points of an end stand exactly in one plane, no other ring changes.
- Where they do not (a file in single precision is enough), the end ring could be all air
  before. No ring then held the next one at the stepover, and the step to it was too
  long. The ring next to it is closer now. So all rings can stand at a different X, and
  there can be more of them.
  Measured on the bar of the issue cut to 20 mm, its end points moved by up to 4 last
  digits: 22 rings before, the second at X-11.530; 25 now, the second at X-12.633, as on
  the bar with flat ends.
- A part of nearly the radius of the ball gets a ring at its end. With a ball of 6 mm that
  is a radius from 2.923 to 3.000 mm at the end. Before, the ball was read as over the
  axis there and the end ring was left out. The other rings move as above. The ball
  center stays more than the radius of the ball off the axis.

The depth that the note gives for stock left at a thin end is read at the same place.
Before, it could be read off a line inside the end face.

**A job that was held can post now.** The first pose is a different one, and the check of
the first turn (#9914) reads that pose. The bar of the issue on a tilt head was held
before (A39.375 B180) and posts now (A90 B0). No check changed. The turn is clear in the
geometry too: with Z and A read at each combination of their places, the tool stays at
least 7.1 mm off the stock.

**Stamp salt.** A stored Rotary Contour on a stated rotary line (of the operation or of
the machine) reads Stale one time. Without a stated line the axis is fitted to a shape of
revolution, a different planner makes the path, and the stamp is kept. A part of
revolution on a stated line does not change either. But whether the part is one is known
only after a read of the whole model, and the stamp does not do that read. So such a job
reads Stale without need. The shipped example `multiaxis/wrapped` is one: it is rebuilt
with its script. Its stamp is the only value that changed: each move and the program are
the same.

**Dropped.**

- The rings themselves a little inward: it moves each posted X station.
- A tolerance for a last touch in the radial drop: it changes each kind that uses the
  drop.

**Not covered.**

- An end whose points scatter by more than 0.001 mm along the axis (a text STL with few
  decimals that is turned off its axis, an inch file with 4 decimals). Its end ring can
  still be in pieces. The start then comes from the shape in the file, and not from the
  last digit.
- A ring in the middle of a part that stands exactly one ball radius from a shoulder
  square to the axis has the same last touch.
- The second job of the issue, a round bar of radius 103.9 mm, stays as it is: a part of
  revolution goes to the waterline planner. With the points moved by the last digit of
  single precision, 19 of 24 meshes start at A0 and 5 at A0.046. The first turn was held
  in all 24.

**Cost to change later.** Small in code: one constant in the radial drop, read in two
places of the Rotary Contour planner. But a different distance changes the end rings of
stored paths, so it needs a new salt, and each stored Rotary Contour reads Stale one more
time. The tests in `rotary_contour_end_tests.rs` pin the distance.
