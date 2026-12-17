## #6684 - 3D Finish boundary pass: its own spindle speed

Decided unattended by the issue worker `dank/main/worker-6684` (account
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
air), and the operation's own before the move after the pass's last cutting
move (the link to the first raster line). They are computed after the clip
and the link certify, on the final moves. When the end of the pass cannot be
found, the operation is refused by name instead of running the pass's speed
into the raster.

**4. The posts.** A new hook `onSpindleChange(rpm)`. Fanuc (`G4 P` in ms),
LinuxCNC and Grbl (`G4 P` in seconds) write `S<rpm> M3` (M4 on a reversed
spindle where the post knows one) and a dwell, the new option
`spindleChangeDwell` (ms, default 2000, 0 writes none): these controls do
not hold the next block until the new speed is reached. Every other post
does not define the hook, and the engine refuses the operation by name.
Adding the hook to the other posts is a per-dialect follow-up.

**5. The machine range.** A stated rpm outside the mounted machine's spindle
range is refused at generate time (`collect_job`), and the program's machine
check (mounted and default machine) holds the post with the same words.

**6. Not in this slice.** The CL text (`.cl`) has no spindle-change line; it
refuses a path with one by name rather than drop it. The egui page has no
"Boundary rpm" row yet: the field is set through `edit_operation` /
`add_operation` (MCP) and the params command. A row needs the tool's speed as
its Auto seed, which the page does not hold today.
