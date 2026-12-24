## #8579 - Clip fixture facets to the stock box before contact sampling

**What was decided:** In `crates/app/src/seat_check_alone.rs::facet_meets`, compute the facet normal and facing direction from the original triangle, then clip the triangle against `[lo - near, hi + near]` using Sutherland-Hodgman before fan-triangulating and scanning rows.

**Why:** A large imported table (e.g. 2000 x 1000 mm) spent the entire 4,000,000-point budget far outside the stock box before reaching the part, so whether a parked vise was spared depended on where the part sat on the table.

**Considered and dropped:**
- Raising `POINTS` globally: still scales with table size and wastes work outside the stock.
- Clipping only in XY: clipping all 6 planes of the grown stock AABB also prevents large vertical walls from spending the budget outside the stock Z span.

**Cost to change:** Low; `clip_to_box` is self-contained inside `seat_check_alone.rs`.
