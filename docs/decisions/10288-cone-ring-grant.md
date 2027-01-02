## #10288 - A cone in one ring is the same metal as that cone in four

- **What was decided:**
  - `ThreadBore::at_top` and `at_exit` excuse a face only when it opens at least 27 degrees off the axis (`MOUTH_NZ`, the limit already chosen for #10167). The absolute part of the normal is the measure: a mouth facet in this mesh points into the hole, so its normal can point down.
  - A face closer to the axis than that, with a corner on the bore circle at the entry or the exit, is not the mouth and not the exit face. One ring and four rings then give one answer. The crests stand in a cone of 20 degrees and leave a cone of 30, as #10167 already recorded.
  - A 45 degree chamfer of 1.0 mm with the entry at its foot still posts, in one ring and in four. A later ring has no corner on the bore circle. It is the same mouth while it stays that steep and is not a flat face. The walk starts at the ring `reach` grants and stops at a flat face, or at a cone closer to the axis than the limit.
- **Why:**
  - A one-ring cone has its low corners on the bore circle at the entry, and its high corners off that circle. The old check excused the whole facet. Four rings put a later ring off the entry, and that ring was refused. The mesh chose the answer.
  - The same 27 degree limit already tells those cones apart. A new limit would be a second rule for one fact.
- **Considered and dropped:**
  - A cap on the height of one facet. A 6 mm cone in short rings would pass a short cap, and a 1 mm chamfer drawn as one tall triangle would not.
- **What stays open:**
  - The other open rows of #10167. This decision closes only the one-ring cone over the entry and under the exit.
- **Cost to change later:** local to `sim::verify` (`thread_bore`, `thread_wall`). `MOUTH_NZ` now lives on `ThreadBore`.
