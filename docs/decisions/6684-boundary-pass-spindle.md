## #6684 - 3D Finish boundary pass: its own spindle speed

Decided unattended by the issue worker (account
`sn3ro`), 2026-12-17. Builds on #5591 (the pass and its feed).

**1. The change is a CL record keyed to a move, with a witness point.**
`cl::Toolpath::spindle` holds `SpindleChange { at, rpm, from }`: the spindle
runs at `rpm` from move `at` on, and `from` is the start of that move when
the change was made. The dump writes a `SPINDLE` record before the move.
- Why: a move index alone goes stale when a later step inserts moves (the
  Do-not-touch link elevation turns one rapid into three). A stale index
  would write the S word at a wrong move. With the witness, a change that
  does not sit on its move is refused by name at the dump
  ("its spindle speed changes do not sit on their moves - refused").
- The steps that move or insert moves carry the record: the rigid
  transforms and the tilted frame map the witness, the link elevation of
  `sim::verify::avoid_links` remaps the index. Every other step that builds
  a new path from fresh moves starts with none.
- Dropped: a per-move rpm on `cl::Move`; it would touch every move
  constructor in the workspace.

**2. The change back states no number.** The second change has `rpm: None`:
back to the operation's own speed, which the dump resolves from the section's
`SpindleSpeed` when it writes. A later edit of the tool's speed (or of the
operation's rpm override) then cannot leave a stale number in a cached path.

**3. Where the changes stand.** The pass's speed before the path's first
cutting move (the plunge into the pass, so the spindle reaches the speed in
air), and the operation's own after the pass's retract: before the move
after the first rapid past the pass's last cutting move, so the S word and
its dwell stand off the surface (a dwell at the pass's last point would mark
the finished wall, and the speed would change under load; review of #7505).
The pass alone links to the first line by one straight feed where the sweep
clears it, which leaves no such move; so a stated rpm makes the pass take the
raster's own retract hop to the first line instead (`retract_link` of
`parallel_with_boundary_plan`), and the boundary-pass note says why. Without
an rpm the path keeps its straight link. The changes are computed after the
clip and the link certify, on the final moves. When the end of the pass
cannot be found, or a later step leaves the pass linked to the first raster
line without a retract, the operation is refused by name instead of running
the pass's speed into the raster or changing it on the surface.

**4. The posts.** A new hook `onSpindleChange(rpm)`. Fanuc (`G4 P` in ms),
LinuxCNC and Grbl (`G4 P` in seconds) write `S<rpm> M3` (M4 on a reversed
spindle where the post knows one) and a dwell, the new option
`spindleChangeDwell` (ms, default 2000, 0 writes none): these controls do
not hold the next block until the new speed is reached. Every other post
does not define the hook, and the engine refuses the operation by name.
Adding the hook to the other posts is a per-dialect follow-up.

**4a. The feed is not scaled with the rpm.** The pass cuts at
`boundary_feed` (or the operation's `feed`) as the user set it, so a boundary
rpm changes the chip load of the pass: set `boundary_feed` together with
`boundary_rpm` (review of #7505). Dropped: to recompute the feed from the
chip load, which needs the tool's flute count and its own decision.

**5. The machine range.** A stated rpm outside the mounted machine's spindle
range is refused at generate time (`collect_job`), and the program's machine
check (mounted and default machine) holds the post with the same words.

**5a. The holder tilt (#5623), added at the merge of `main` by a contributor agent
(account `mkinney`), 2026-12-19.** The holder tilt runs after the changes are
placed, and a lean builds a new path from fresh moves. That path starts with
no change, so the pass would run at the tool's speed without a message. A
lean of a path with a spindle change is refused by name; a path that stays
upright keeps its changes. Dropped: to carry the changes onto the leaned
moves, which needs its own tests of the posted 5-axis program.

**6. Not in this slice.** The CL text (`.cl`) has no spindle-change line; it
refuses a path with one by name rather than drop it. The egui page has no
"Boundary rpm" row yet: the field is set through `edit_operation` /
`add_operation` (MCP) and the params command. A row needs the tool's speed as
its Auto seed, which the page does not hold today.

**6a. The page table of `main`, at the merge of 2027-01-01 (`worker-2`, account
`NeoTech`).** `main` now asks one page control for each field of the draft
(`op_page/table_tests_kinds.rs`). `boundary_rpm` has no row (6), so the 3D
Finish pin names it as the one field without a control. Dropped: to add the
row in a merge, which is new page work with its own Auto seed and look. At the
same merge `Leave::lift` (#8072) raises each change's witness with its move,
and the cache loader (#9714) reads the changes.

**7. The chip-load gate and the file version, at the delta review of
2027-01-01 (`worker-7505b`, account `sn3ro`).** `main`'s chip-load gate
(#8143, `chip_pair`) judged every feed at the operation's speed. With a
boundary pass and a boundary rpm it now judges the pass's feed
(`boundary_feed`, or `feed`) and the plunge into the pass at the pass's rpm,
and the other feeds at the operation's speed (`chip_pair::feeds::own_speed`);
the line names the speed it used. The certified links between pieces of the
pass run under the pass's speed at the operation's feed; they ride over the
stock and cut no chip, so the gate does not judge them. An rpm with the pass
off changes no program and steps no version. Over the stock of an earlier
operation, link certification keeps the hop from the pass to the first line
a retract (`certify_links_keeping`), so the change back stands in air. A stated `boundary_rpm` steps the project
file to v120 and the cut recipe library to version 6 (`PARAMS_STEPS`,
#10006), so that an older release refuses the file instead of posting the
pass at the operation's speed. Dropped: a per-move chip judge that reads each
move's rpm from the path's changes; the pass is the only part of any
operation that runs at another speed today.
