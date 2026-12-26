## #8579 - Clip fixture facets to the stock box before contact sampling

**What was decided:** In `crates/app/src/seat_check_alone.rs::facet_meets`, compute the facet normal and facing direction from the original triangle, then clip the triangle against `[lo - near, hi + near]` using Sutherland-Hodgman before fan-triangulating and scanning rows.

**Why:** A large imported table (e.g. 2000 x 1000 mm) spent the entire 4,000,000-point budget far outside the stock box before reaching the part, so whether a parked vise was spared depended on where the part sat on the table.

**The smallest contact:** After the clip, a facet that covers only a thin edge of the stock is a thin strip, and each strip gets a row of points. So an overlap of 0.02 mm would excuse the vise. Before the clip, that answer depended on the length of the slab. Now the clipped part of a facet must be `CONTACT` = 0.2 mm wide, measured on the whole clipped polygon, not on one triangle of its fan. A facet that is itself narrower counts as before: it is a piece of a fine mesh. So a graze by a mesh of such narrow facets can still count. The other direction is the safe one: a real contact that the edges of the mesh cut into narrow parts only leaves the vise held.

**Considered and dropped:**
- Each contact counts, however narrow: it is one rule, but it goes to the side that posts.
- Raising `POINTS` globally: still scales with table size and wastes work outside the stock.
- Clipping only in XY: clipping all 6 planes of the grown stock AABB also prevents large vertical walls from spending the budget outside the stock Z span.

**Cost to change:** Low; `clip_to_box` is self-contained inside `seat_check_alone.rs`.
