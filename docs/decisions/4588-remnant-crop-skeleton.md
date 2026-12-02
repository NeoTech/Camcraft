## #4588 - Remnant crop cuts and skeleton cut-up: a kernel and a final phase, no app surface yet

**What was decided**

- The generator is in `camcraft_geometry::nesting::remnant` (`plan_remnant`).
  It reads a `SheetPlacement` and gives the cuts as kerf centre lines, the
  severed remnant outline and the skeleton region.
- The motion side is `camcraft_motion::sheet::remnant::append_final_phase`.
  It lays the cuts behind the part cuts of an existing sheet path. The part
  moves stay the unchanged head of the path.
- Order of the final phase: each skeleton chop first, then the crop cut.
- A crop cut is straight (one line, edge to edge) or stepped (N equal bands;
  in each band the line stands beside the farthest part of that band).
- Each centre line stands off each part by clearance + kerf / 2 + 0.02 mm.
  A grid line that would cross a part is trimmed there. A crop cut that
  leaves less than the stated minimum remnant width is refused by name.
- The protected material is each cut footprint with its holes filled. No
  chop is laid inside the hole of a part.
- The plan is proved two times. `plan_remnant` intersects the kerf region of
  the finished cuts with the parts, their clearance band and the remnant,
  and refuses on any shared area. `append_final_phase` runs a kerf law over
  each lit move and refuses by name. It never trims.
- On a plasma path each final cut gets a `TorchSpan` (role `OPEN`).
- The remnant outline excludes the kerf and the 0.02 mm guard. Each point of
  the outline is material.
- No command, no `.camproj` field and no MCP tool are in this PR.

**Why**

- Chops first: the remnant still holds the sheet while the scrap is chopped.
  After the crop cut the two pieces can move, and a chop would then cut a
  sheet that is not where the program thinks it is.
- An open run of a profile operation is not judged by the kerf law, and the
  sheet cut order sorts open runs between the rings. A crop cut passed as an
  open run could run before a part and would not be judged. A separate final
  phase closes the two gaps.
- The 0.02 mm guard covers the 5 um flattening of a round offset and the
  micron lattice. With it the Region proof needs no tolerance: the shared
  area is exactly empty.
- Filled holes: the slug of a hole falls before the final phase. A chop there
  cuts air, and a part nested in the hole would be at risk.
- The nest has no ECS entity, no project-file record and no command yet
  (#2160 is open, #2161 too). A remnant command needs the nest entity to
  refer to. The "Done means" of the issue asks for geometry and motion
  tests, and those are here.

**Considered and dropped**

- New `CutPhase::Crop` / `CutPhase::Skeleton` variants in
  `nesting::cut_order`. That planner orders closed features by containment.
  The final cuts are open lines outside each part and need no containment
  order. Two more variants would change each `match` on the phase for no
  gain. Dropped; the final phase is a separate list that is cut last.
- Crop cut first, chops second. Dropped for the reason above.
- Trimming in the motion layer. Dropped: a trim there would hide a wrong
  plan. The planner trims, the path generator only refuses.
- A staircase that follows the part outline exactly. Dropped: bands of equal
  height are simple to verify and give a remnant with few edges, which the
  remnant nesting of #2164 can reuse.
- Square kerf ends in the proof. Dropped: a square end reaches kerf / 2 * 1.41
  and gives false refusals at small clearances. The proof uses round ends,
  grown by the flattening tolerance.
- A minimum kerf below 0.05 mm. Dropped: the quarter-kerf gap between a chop
  end and the remnant must be larger than the flattening tolerance.

**Cost to change later**

- The order of the final phase is one `extend` order in `plan_remnant`. The
  motion side cuts in the order that it is given.
- The app wiring (commands, `.camproj`, MCP tools) is new work on #2160's
  nest entity. It calls `plan_remnant` and `append_final_phase` without a
  change to them.
- `RemnantPlan::remnant` is a plain `Region`. #2164 and #2406 can read it as
  a sheet outline directly.
