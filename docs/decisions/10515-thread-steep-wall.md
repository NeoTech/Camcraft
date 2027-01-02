## #10515 - Refuse a steep upper wall in one ring and a chain of thin sliver rings over the entry

- **What was decided:**
  - Share `MOUTH_NZ` (`0.45`, ~27 degrees off the axis) between `thread_bore` and `thread_wall` by defining `pub(super) const MOUTH_NZ` in `crates/sim/src/verify/thread_bore.rs` and reusing a small `abs_nz` helper for unit normal `|n.z|` (returning `None` on degenerate triangles).
  - In `ThreadBore::at_top`, require `abs_nz(t).is_some_and(|nz| nz >= MOUTH_NZ)` in addition to the existing height and on-circle vertex checks. A one-ring nearly straight upper wall over an entry chamfer (whose top corners step outside `WALL_BAND` so `read` classifies it as non-wall) is no longer excused as an entry mouth face.
  - In `thread_wall::opens`, grant the thread-depth `small` limit only to a single rounded sliver ring whose connected slivers span at most `ROUND_TOL + PLANE_TOL` (0.02 mm) in height, not to a stacked chain of thin sliver rings. Chains such as M3 (2.5°, 0.25 mm, 14 rings) and M8 (2°, 0.6 mm, 32 rings) fall back to `WALL_BAND` and must pass the round circle test.
  - Add `crates/app/src/operation/stamp_10515.rs` salting each internal `Thread` (blind or through) so previously cached judgements are re-evaluated once.
  - Update "What stays open" in `docs/decisions/10167-thread-bore-upper-feature.md` to name the nearly straight upper wall in one ring as requested by the issue.
- **Why:**
  - Point 2 (M5 x 0.8 blind bore, 0.086 mm chamfer, 0.34° upper wall to Z28.8 in 1 ring): the top corners stand > 0.1 mm off the minor circle, so `wall_probe` reports `wall = false` and `at_top` excused the whole face solely from its foot corners, allowing the thread cutter to cut ~0.35 mm into the wall over ~5 mm. Requiring `|n.z| >= MOUTH_NZ` reuses the existing 27° limit from #10167 without introducing a new constant.
  - Point 3 (M3 2.5°/0.25 mm in 14 rings; M8 2°/0.6 mm in 32 rings): rings ≤ 0.02 mm tall classify each face as a sliver, giving the entire chain the thread depth as `small` instead of `WALL_BAND`. Measuring connected sliver height keeps the exception scoped to a single rounded ring while keeping `a_small_round_of_an_insert_bore_posts` and `a_small_round_in_a_rounded_mesh_is_the_mouth` green.
- **Overlap with open PR #10477 (#10288):**
  - Open PR `#10477` (`#10288`) also moves `MOUTH_NZ` to `thread_bore` and adds the `MOUTH_NZ` check in `at_top` (and `at_exit`, plus a later-ring chamfer walk). This branch leaves `at_exit` and the later-ring chamfer walk untouched so the change stays minimal for `#10515`; whichever PR merges second will see a straightforward conflict in `thread_bore.rs`/`thread_wall.rs` `MOUTH_NZ` and `at_top`.
- **Considered and dropped:**
  - Modifying `at_exit` or the multi-ring chamfer walk: out of scope for `#10515` (covered by `#10288` / `#10477`).
  - Removing the sliver exception completely: unnecessary to risk single-ring rounded-mesh edge breaks when scoping the exception to connected sliver height ≤ `ROUND_TOL + PLANE_TOL` closes stacked sliver walls cleanly and preserves all round controls.
- **Cost to change later:** local to `sim::verify` (`thread_bore`, `thread_wall`) and `app::operation` (`stamp_10515`).
