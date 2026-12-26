## #9133 - Each depth check of a 2D Contour reads the stock's own top

**Decided:** Each place that asks how much stock stands under a feed reads `contour_arc_lane::stock_ceiling`, not `ContourParams::entry_top`. The places are the link from a Helix transition (`contour_new_column`), the Arc descent into a column that no level opened and the straight Ramp chord (`contour_bore`), and the starts, orbits, pieces, leads and open contours beside a "Do not touch" item (`contour_avoid_*`).

**Why:** The application leaves `material_top` empty where the stock over Top Z is not higher than the plunge height. `entry_top` is then Top Z, so a feed cut the carried stock and one stepdown together (7 mm at a stepdown of 4 mm). The job posted with no warning.

**Kept on purpose:** The stops of the rapids and the start heights of the descents still read `entry_top`. The application finds the carried stock by a rapid that ends in it (`carry_need`). A higher stop would hide the stock from it.

**Considered and dropped:**

- State `material_top` for each stock over Top Z in the application: it moves the rapid stop of each contour under such stock, also where the path was correct.
- A change of `entry_top` itself: the same effect on the rapids.
- A change of `contour_peck::uncut_floor`: no path of the probes needed it. A ring without an item starts on the cut of the level above, and beside an item `stock_planes` steps down first.
- A change of `contour_pass_floor::cut_above`: open PR #8601 has it.

**Known limit:** `stock_ceiling` is one height for the whole stock. Where a stepped stock is lower, the contour gets extra passes in air, not a deep cut.

**Stamp:** A saved contour that can hold such a cut reads Stale one time (`stamp_9133`): on the bore side with a Helix transition into a new column, an Arc descent or a Ramp entry, and each contour with an item. The carried stock is not a parameter of the operation, so a contour without it is marked too.

**Cost to change later:** The argument of one function at each place and two scoped salts. No stored field, no project format and no parameter changes.
