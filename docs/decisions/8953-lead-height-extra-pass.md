## #8953 - 2D Contour, Inside, beside a "Do not touch" item: the lead-in height no longer turns off the extra pass

**What was decided.** The check for standing stock at a new ring start
(#8529) reads the lead-in of the bore side at the level itself. Before, it
read the lead-in at the vertical lead-in height over the level. The wall side
does not change.

**Why.** Only a dive stops at the lead-in height. On the bore side, each
entry (Ramp, Plunge, Helix, Arc) goes down to the level, and the lead-in is
cut flat there. With a height of one stepdown or more, the old check read a
plane that the level above had cut, and the extra pass was not made. The Ramp
then went down in rapid 3 mm into stock. The other entries fed 8 mm deep with
a stepdown of 4 mm.

**Dropped.** To make the bore side's entry stop at the lead-in height: that
is a new behaviour for each inside contour, with or without an item. To
refuse the operation: the extra pass cuts the part within the stepdown.

**Saved projects.** A 2D Contour takes a new scoped salt in its stamp
(`stamp_salts.rs`) when it has a "Do not touch" item, a lead-in height more
than 0, and a side that can be Inside. Its saved path reads Stale one time
and does not post until it is generated again. Each other operation keeps
its stamp.

**Cost to change later.** Low. One line in `contour_avoid_start.rs`. A change
of it needs a new salt.
