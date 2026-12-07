## #1449 - 2D Adaptive pre-drilled entry: seat the plan on a hole proved to the last level

Fourth slice of #1449. The 2D Adaptive reads `links.approach.predrilled`.

**What was decided**

1. **One proof for the two kinds.** The 2D Adaptive calls
   `operation::predrilled_entry::proved_holes`, the function of the 2D
   Pocket: the drill is at least the tool diameter plus 0.1 mm a side, the
   prior stock grid is open under the tool disc, and the point cone is not
   counted. No proof code is copied. `proved_for_adaptive` only decides if
   that function is called.
2. **The plan is seated on the hole.** The Adaptive (HSM) plan grows from
   one entry spot and counts on a bore there. With a proved hole, the spot
   is the hole centre and the bore is the tool's own disc
   (`machining2d::adaptive_predrilled`). This is the plan of a plunge
   entry, moved onto the hole. The entry law of the ladder
   (`predrilled::entry`, not changed) then plunges down the hole on each
   level. The proof covers the tool disc plus 0.1 mm a side and no more.
   Thus the first turn out of the hole is over the optimal load, as it is
   for each plunge entry of the Adaptive. The plan says this in its own
   notes ("the axial bore ... is tool-size", "worst planned load"). The
   app test pins that the note is there.
3. **The hole must reach the last cut level.** The Pocket uses a shallow
   hole for the levels that it reaches. The Adaptive does not: the plan
   has one entry spot for all its levels, and a lower level would start
   from a bore that the plan did not count on. A shallow hole keeps the
   asked plan and the asked entry, with a note that has the two Z values.
4. **No hole goes to the ladder beside an unseated plan.** If no hole
   seats the plan, `passes_from` hands the ladder no hole. A plunge down a
   hole beside a plan that counts on its own helix bore feeds through
   solid at a load that the plan did not read and does not name.
5. **A seated plan that fails gives way to the asked plan.** If the plan
   from the hole is refused (crossing, budget, rest share), the asked plan
   is planned as if the flag were off, with a note. The flag never makes
   an Adaptive fall back to Offset rings that it did not fall back to
   before.
6. **Plans that do not read holes say so; they are not refused.** Rest
   machining, the Trochoidal method, "Do not touch" items, a pass start of
   Inside or Outside, and a tool that is not centre-cutting keep the asked
   entry with a named note. The Pocket refuses rest machining with
   pre-drilled entry at the door (`REST_PREDRILLED`); the Adaptive gives
   the note. The asked entry is always safe, and the issue asks that a
   region without an entry position keeps its helix or ramp.
7. **The v63 migration still drops the flag.** A retired Pocket with the
   Adaptive strategy becomes a 2D Adaptive without the flag, as before.
   Only the words of its note changed, because the old words ("2D Adaptive
   does not support pre-drilled entry yet") are no longer true.
8. **The tests join the `predrilled_entry` binary.** The app tests are in
   `crates/app/tests/predrilled_entry/adaptive.rs`, a module of the
   existing binary. No new test binary is made, and the top-level file
   stays under 400 lines.

**Why**

- The Prime Directive: an unproved hole is never air, and a plan never
  runs at a load that it did not read. Each case that is not served is
  visible as a note on the path.
- The Adaptive is chosen for its bounded load. The Pocket's re-seat (a
  full-width first move from the hole wall) is correct for rings and rows.
  For an Adaptive plan the load of that move must be in the plan, so the
  plan itself starts at the hole.

**Considered and dropped**

- *Pass the holes to the ladder only (the Pocket's way).* The tool would
  plunge at the hole and feed through solid to the plan's own start. The
  load there is not bounded.
- *Change the asked entry to Plunge for a seated plan.* The ladder uses
  the asked entry also for a separate piece of the area and for a solid
  restart. Those would then plunge into solid where the user asked for a
  helix.
- *Serve the upper levels of a shallow hole.* This needs a plan for each
  level. It is new planner work, not a part of this slice.
- *Refuse rest machining with the flag at the door, as the Pocket does.*
  A note is enough for safety, and the brief of the slice asks for the
  normal entry with a note.
- *Carry the flag through the v63 migration.* It changes what an old
  project cuts after it is opened. That needs its own issue.

**What it costs to change later**

- `hsm_passes` and `adaptive_ordered` got one parameter (`seat`). A plan
  for each level, or more than one seat, would replace it.
- A drill much wider than the tool gives a real bore that holds the load
  on the first turn. To use it, `PreHole` must carry the radius that the
  stock grid proves open, and the seat must pass it to the plan as its
  bore. This is owed work; the proof and `PreHole` are not changed here.
- The gate in `types/sane.rs` and `job.rs` names the kinds that read the
  flag. PR #5412 (Slot) changes the same lines. The merge of the two is
  the union of the kinds in both `matches!` and in the refusal text. The
  test `the_slot_flag_is_an_undoable_edit_and_other_kinds_still_refuse_it`
  of PR #5412 uses the 2D Adaptive as its refused kind: after both PRs
  merge it must use a kind that still refuses the flag (the Contour).
- Still owed on #1449: the 3D roughing kinds, the UI group on the 2D
  Adaptive and Slot pages, rest machining, the Trochoidal method and "Do
  not touch" items on the 2D Adaptive.
