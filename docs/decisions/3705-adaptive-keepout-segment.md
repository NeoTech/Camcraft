## #3705 - 2D Adaptive with Do not touch: the planner reads each feed along its whole run

**What was decided.**

- `confined` (the confinement check of 2D Adaptive's Trochoidal method) reads each cutting move along its whole run. It clips the move's cutter-centre polyline against the area (grown by `CONFINE_TOL`). Before, it read only the chord ends. A straight feed between two held ends that crosses a cut-away part of the area (a 'Do not touch' keep-out) is now refused in the planner. Before, the post gate `verify_avoid` refused it later. `layout_confined` calls the same check, so the lane planner now rejects such a layout and tries the next one.
- The point that the refusal names is the middle of the first stretch outside the area. Its height is read along the move.
- The Spiral method with a keep-out adds one note: `Do not touch (<items>): about X mm2 (Y %) of the region next to the items stays uncut - a following operation must clear it`. X is the area that the tool reaches without the keep-out minus the area that it reaches with it. Each area is the cutter-centre area grown by the tool radius. Y is X as a share of the first area. The note shows above the Trochoidal method's own threshold (`REST_NOTE`, 0.5 %).
- `crates/ui/src/egui_app/tests/do_not_touch.rs` (470 lines) is split. The viewport marks cache test moves to `do_not_touch_marks.rs` (182 lines). The old file keeps 297 lines.

**Why.** The issue asks for the full segment check in the planner, a measured clearance assert, a blocked post in the no-room test and the Spiral note. The clip of `Region::clip_polyline` is exact for straight runs. A dense sampling would cost more and could still miss a thin part of the keep-out.

**Considered and dropped.**

- A check of each segment alone (one clip for each segment). It builds the boundary edges again for each chord. One clip for each move does the same work once.
- A Spiral note in the Trochoidal wording ("outside the cutter's reach"). The Spiral area is the keep-out's loss, not the reach of a lane, so the note names the items.

**Cost to change later.** Low. The check is one function (`run_outside` in `adaptive_troch_check.rs`). The note is one block in `adaptive_avoid.rs`.
