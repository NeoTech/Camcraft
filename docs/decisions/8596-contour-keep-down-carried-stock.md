## #8596 - A Keep down ring link reads the real first level and the raw stock

**Decided:** `contour_pass_floor::cut_above` lets a ring link of a 2D Contour stay down without a proof in two cases only:

- The level is the first one that the path can have (`ContourParams::first_cut_z`, #9043): Top Z with stock carried over it, else one stepdown under Top Z. It reads `levels::stock_over`, the test that the level list uses.
- The top of the raw stock (`ContourParams::raw_stock_top`, #9043) is at most one stepdown over the level.

On each other level, a level above must have fed the same way, at most one stepdown higher, as before.

**Why:** The old test allowed the carried stock plus one stepdown under the top of the stock. That is always one stepdown under Top Z. With carried stock the levels start at Top Z, so the second level passed too. Its link cut the carried stock plus one stepdown (7 mm at a stepdown of 2 mm), and no note named it.

The second case is for a whole-model contour. With less than one stepdown of carried stock, a ring of a later depth band starts one stepdown under the stock top, which is under Top Z (`contour_whole_reach::upper_levels`). No level above it cut there, and none is necessary. Without this case the link lifts, finds no opened column, and the operation is refused, although the link is correct.

**Also decided:** A lifted link goes over the carried stock also where only `stock_top` states it (`contour_arc_lane::lift_plane`). The retract plane can be under that stock. The old deep feed must not become a rapid through the stock. A path with both values keeps its hop.

**Relation to the old test:** Each link that passes now also passed before, apart from the slack of 0.000001 mm: two levels that are closer than that count as one. So the change can only lift a link or refuse an operation; it does not post a job that was refused.

**A tilted frame:** An upright operation reads its rapids against the stock and plans again. An operation in a tilted frame does not. So there the rapid down of a lifted link stops over the top of the raw stock (`contour_arc_lane::rapid_top`), as the start of a band does (#9037).

**Considered and dropped:**

- `(entry_top - top_z).max(stepdown)` in place of the sum: it breaks the pin of #8368 for a job that states only `material_top`. Such a path starts one stepdown under Top Z.
- `entry_top()` as the top of the raw stock: it does not read `stock_top`. A job that states only `stock_top` gets the error of #8596 again.

**Stamp:** A saved 2D Contour with pass link Keep down reads Stale one time (`stamp_8596`). This also marks a contour without carried stock, because the carried stock is not a parameter of the operation.

**Cost to change later:** One condition and one scoped salt. No stored field, no project format and no parameter changes.
