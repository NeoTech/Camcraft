## #5621 - An open chamfer run reads its wall under the picked edge when Top Z stands above it

**What was decided**

1. An open 2D Chamfer run on the model first looks for its wall at the
   programmed chamfer depth, under Top of Part Z, as before. Only when no
   wall is there, and Top of Part Z stands above the picked edge, it looks
   just under the picked edge's own Z (`chamfer_wall::read`). A run with no
   wall at either place is still refused with the same text.
2. The picked edge's Z reaches the kernel as one `Option<f64>` for each
   run (`chamfer_open_runs_on_edges`). The app reads it at collect time
   (`operation::chamfer_edge_z::of_runs`): the Z of the picked open chains
   whose two ends lie on the run. A chain that is not level, or chains of
   one run at different levels, give `None`, and `None` keeps the old read.
3. When the wall is read under the edge, the tool's body is read against
   the model from the edge up, not from Top of Part Z up
   (`BodyLevels::read_above`, `ChamferBody::over` the edge Z). A lifted
   run that ends at a wall above its edge is refused by the existing
   "ends at a wall" text.
4. The open sketch (DXF) chain refusal stays in this PR. Refusal 3 of the
   issue (the tip offset that loses a span) stays too.

**Why**

- 1: the report's case (a flat-tip chamfer mill stated sharp, each height
  written 1.025 higher, #3373) puts both probe heights above the part, so
  the run was refused, while a closed ring with the same Top Z generated.
  The fallback changes no run that generated before: such a run found its
  wall at the programmed depth and never reaches the fallback.
- 2: the runs of a selection are 2D and joined, so the Z of a pick is not
  in them. Each run gets its own Z, not one list for the operation, so the
  side of one run is never read from the level of a different pick.
- 3: with the old read from Top of Part Z up, the part of the model between
  the edge and the lifted Top Z was never read against the tool. Before
  this change such a run was refused for its missing wall, so the gap
  could not cut. Now the run generates, and the gap must be read.
- 4: an open sketch chain has no model wall, so its material side must be
  stated. 2D Chamfer has no per-chain side (its sketch plan resolves with
  no chain overrides), and an open chain gives verification no closed
  region to credit the bevel to. That needs a new operation parameter with
  its command, project file, MCP and panel parts, and a verification rule.
  It is its own issue-sized change under the safety floor.

**Considered and dropped**

- Read the wall under the edge's Z in each case. Dropped: a run with Top
  of Part Z a little above or below the edge generates today from the
  programmed depth; a second rule for it could move such a path.
- Find the edge Z in the kernel from the model's facets, or search the
  sections downward from Top of Part Z. Dropped: a new geometric search
  that can find a different edge than the picked one.
- One list of picked levels for all runs. Dropped: see "Why", 2.
- A new field in `ChamferParams` or `ChamferBody`. Dropped: both are built
  by struct literal in many tests; a new door keeps the two old doors and
  their tests as they are.
- An unchanged body read for the lifted run. Dropped: see "Why", 3.

**Cost to change later**

Small. The fallback is one branch in `chamfer_wall::read`, the Z is one
job field (`GenJob::chamfer_edge_z`). When an operation reads a flat-tip
chamfer mill (#3373), the lift is no longer needed, and the fallback can
stay as it is.

**Not exercised**

The edge break of a lifted run is recorded at Top of Part Z, as a closed
ring records it. The pinning test `the_lifted_open_run_verifies_and_posts`
reads the verification gate for that case.
