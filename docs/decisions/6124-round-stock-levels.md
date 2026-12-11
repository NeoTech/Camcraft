## #6124 - a thin stock margin: rough every level, or refuse by name

**What was decided.**

1. *The rule.* The 3D Pocket ladder now tracks whether a level meets the
   model: the level's target is smaller than the footprint. When every
   level that meets the model is too narrow for the tool and only the
   levels above the model cut, the path carries a second note,
   `NO_LEVEL_ON_MODEL` ("3D Pocket cut no level beside the model ...").
   On a whole-model 3D Pocket or Multi-Axis Rough whose stock stands
   beside the silhouette, the app refuses on that note by name:
   `open_side::uncut_beside`. The refusal is a `GenError::Invalid` with
   the moves as a ghost, so the op reads Failed in the Issues card and
   never ok.
2. *The footprint.* A cutter centre stands `r + leave` inside the
   footprint and `r + leave` off the part. So the footprint must reach
   `2 (r + leave)` (+ 0.1 mm) past the silhouette for a level beside the
   wall to cut. `open_side::wall_reach` grows the whole-model footprint to
   that reach only in these cases:
   - the footprint does not reach that far already (more than 1e-3 mm²
     is missing), and
   - stock stands outside the silhouette (more than 0.05 mm beside it).

   The growth is cut to the reach of that stock, and the setup's other
   parts stay out (the `keep_out` of `open_sides`).

   The output is unchanged in these cases:
   - every side has a stock margin of at least `r + 0.11 + 2 leave`
     (Offset rings and the other non-air bands);
   - for the Adaptive air band, every side has a margin of at least
     about `0.09 + leave`;
   - the stock is the part's own footprint.

   These are pinned by `open_side::law`. The output changes in two
   cases:
   - a margin under that threshold. Every level beside the wall now cuts.
   - one face flush with the stock while the margin elsewhere is wider.
     The footprint then grows past the flush face near its corners, within
     the reach of the stock beside the other faces, never along the whole
     face. Those are air cuts. `a_flush_face_grows_only_near_its_corners`
     pins this.
3. *Cache.* The stamp gets a scoped salt `wall-reach-6124`
   (`operation/stamp_6124.rs`, called from `stamp_full`) for a 3D
   Pocket or Multi-Axis Rough whose source is a model entity
   (`SrcRef::Entity`, `stamp_6124_tests`). Those caches read Stale once.
   An op with another source (the stock, picked faces, a sketch) keeps
   its stamp: its footprint and its refusal law did not change, and it
   only gains the new note. A whole-model op with area controls is
   salted too, although its footprint did not change; it reads Stale
   once for nothing, which is harmless. The committed examples that hold
   a whole-model 3D Pocket are restamped (stamp lines only).
   `GENERATOR_OUTPUT_VERSION` is not bumped, so the stamp of no other
   kind moves.

**Why.**
- The Prime Directive: a result that leaves the stock beside the part
  standing at every real level must not read ok.
- A refusal in the ladder alone was wrong. The ladder does not know the
  stock: a part whose stock is its own footprint (`pocket3d_air_band`) has
  nothing beside it, and the levels above it are the real cut. So the
  ladder names the fact, and the app, which knows the stock outline,
  decides.
- The widened ring stays out of the part: the level law subtracts the
  part at each level, and the centre is eroded by `r + leave`. It stays
  out of the other parts through `keep_out`. Like the existing band
  (which already lets the disc reach r past the stock), the ring runs in
  the air past the stock. A fixture there is judged by the post gate's
  fixture law on every move. The Adaptive air band refusal judges it
  first where it applies.

**Which levels count as covered.** A level that meets the model counts
as covered only on a positive event: a pass cut there, the Trochoidal
method cut it, or the program ahead had already cleared it (the mask
leaves no centre). Any other exit of the level loop cuts nothing beside
the model and covers nothing. That includes a level the model fills, a
level whose cuts the "Do not touch" items blocked, and a plan with no
pass. These pins hold it:
- `a_trochoidal_run_that_cut_beside_the_model_is_not_named_uncut`
- `a_level_the_program_ahead_cleared_counts_as_cut_beside_the_model`
- `a_level_the_model_fills_does_not_count_as_covered`
- `a_level_do_not_touch_blocked_does_not_count_as_covered`
- `a_flanged_block_whose_lowest_level_the_flange_fills_still_refuses`
- the unit test in `tool_fit`

`tool_fit::Skipped` keeps the record. The ladder hands it each level's
target (`read`), each skipped level (`level`) and each positive event
(`cut_at`, `cut_if`).

**Multi-Axis Rough notes.** The axis stamping (`multiaxis::stamp_axes`)
built a new path and dropped the ladder's notes. Multi-Axis Rough
therefore never named its skipped levels, and the refusal could not see
them. `multiaxis_rough_prev` now carries the ladder's notes in front of
its own. They are status text only: no move changes.

**What is refused, and what is not.** The refusal fires only when every
level that meets the model is skipped and no level beside it cut. A
partial skip, where some levels beside the model cut and some are too
narrow, keeps the #4739 note and reads ok, as before. Every whole-model
3D Pocket ladder reaches this law: Offset rings, Waterline, the offset
shells, the rest leg's coarse ladder, Trochoidal, Adaptive (both plans),
the predrilled, picked-start and Do-not-touch ladders, and Multi-Axis
Rough. Rotary Offset unwraps each level into the same ladder, but its
stock beside the model has to be read in the unwrapped frame. It is
#6168, a follow-up.

**File sizes.** `stamp.rs`, `generate.rs` and `ladder.rs` were already
over the 400-line limit, and none of them grows in this PR:
- The salt and its test seam live in `operation/stamp_6124.rs`. The one
  call line in `stamp_full` is offset by joining a two-line comment.
- `open_footprint` returns the stock-beside flag, and `uncut_beside`
  runs in the existing `Ok(path)` arm.
- In the ladder only five existing lines change. They hand the level
  record to `tool_fit::Skipped` (`new`, `read`, `cut_if` twice, `cut_at`),
  and no line is added.

**Known limit.** `stock_beside` reads the stock outline, not what earlier
operations left. A whole-model pocket that runs after a contour has cleared
the area beside the part refuses even though that stock is gone, but only
when `keep_out` blocks the growth and every level beside the part is
skipped. This is rare, and it errs on the safe side.

**Considered and dropped.**
- A global `GENERATOR_OUTPUT_VERSION` bump: every kind's caches would go
  Stale, and every committed example would need a restamp, for a change
  to two kinds.
- Widening the footprint of every whole-model op to `2r`: wide-margin
  outputs would change, with churn but no fix.
- Refusing for a picked or controlled region: its footprint is the user's
  boundary, and the app cannot tell whether stock stands beside the model
  there. The note still names the case.

**Adaptive.** The air band (`2r + leave` past the stock) already reaches.
On the round repro the HSM plan is refused or over load at every level,
and it falls back to Offset rings, which now cut the skin to the bottom.
No Adaptive test is committed: one run of both round parts took
1157 s (about 19 minutes) in debug. The readings are in the PR.

**Cost to change later.** These can change in one place each:
- the refusal text and condition: `uncut_beside` and `stock_beside`;
- the reach law: `wall_reach`;
- the scoped salt.

**Restamp.** The 3D Pockets of `examples/catalog/3d/rest` (two) and
`examples/catalog/3d/rough-finish` (one) are restamped: stamp lines only,
the values read from the branch's `op_stamp` after they were checked
fresh on `origin/main`. `examples/guide-3d.camproj` is left as it is: both
its ops already read Stale on `origin/main` (stored stamps unequal to the
main stamps), so a restamp here would mark a cache fresh that this PR
did not prove.
