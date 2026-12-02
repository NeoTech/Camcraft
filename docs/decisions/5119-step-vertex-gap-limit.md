## #5119 - The STEP vertex gap limit follows the file's stated tolerance

**Decided.** A vertex of an imported STEP solid may sit off the ends of its
edges by the distance uncertainty that the file states
(`UNCERTAINTY_MEASURE_WITH_UNIT` in a `GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT`,
converted to mm by the file's own length unit; the least value when the
file has more than one context). The limit has two bounds:

- It is never under `HEAL_GAP_LIMIT` = 0.001 mm. A file that states no
  tolerance, or a tolerance under 0.001 mm, keeps the old limit. No model
  that imported before is refused now.
- It is never over `VERTEX_GAP_CAP_MM` = 0.01 mm, whatever the file states.
  A file that states 0.05 mm is held to 0.01 mm, and a gap over 0.01 mm is
  refused by name.

The refusal names the gap, the limit used, the tolerance that the file
states, and the bound that applied (for example `limit 0.01 mm; the file
states a tolerance of 0.05 mm, over the cap of 0.01 mm`). The code is in
`crates/kernel/src/step_vertex_gap.rs`. Both checks of
`solidcore_step/record.rs` (the healed body and the source-topology retry)
use the same limit. Every STEP model path of the app goes through
`read_guarded`, so `parse_with_cause_in`, MCP `import_model` and the GUI
import use the same rule. A `.solidcraft` body states no tolerance and keeps
0.001 mm.

**Why.** The fixed 0.001 mm limit was a bench value "to be revisited against
real-world models" (decision 27). It is in mm, so it is 25.4 times stricter
in the units of an inch file. The reporter's Fusion inch file (#4100) states
0.01 mm and has a largest gap of 0.0017 mm: six times inside its own
tolerance, and refused. The same geometry in mm units imported. A file's
stated uncertainty is the accuracy that its writer claims for its geometry,
so a gap inside it is not a defect of the model.

Why 0.01 mm for the cap: it is the least edge-to-surface cap of any file
(`MAX_EDGE_GAP_MM`, decision 2976), so a vertex is never allowed farther off
than an edge of a file with no tolerance. It is half the edge-gap cap that
no file can raise (0.02 mm), and it is under the finishing tolerance of a
machined part (a common general tolerance is 0.05-0.1 mm, a tight one
0.01-0.02 mm). A gap of this size moves the model by less than the chord
tolerance that the mesher uses.

Why the factor 1 (the edge gap uses 2): the vertex gap is measured exactly,
at the vertex and the curve end. The edge gap is sampled along the edge, so
it needs a margin. The vertex gap does not.

**Dropped.**
- Keep 0.001 mm and convert it to file units (0.001 inch = 0.0254 mm for an
  inch file). Dropped: the unit says nothing about the accuracy, and an inch
  file would get a limit 2.5 times over the cap.
- Twice the stated tolerance, as for the edge gap. Dropped: see the factor
  above; a file inside its own tolerance does not need the margin here.
- Let a stated tolerance under 0.001 mm make the limit stricter. Dropped:
  files that import now would be refused, and 0.001 mm is already under any
  machining tolerance.
- No cap. Dropped: a sloppy file (for example one that states 1 mm) would
  widen the limit without bound (Prime Directive).

**Side effect on the #3252 pins.** Their split box stated 0.01 mm. With
this rule that tolerance accepts the healed body, so the source-topology
retry that they pin would not run. They now state 0.001 mm, which keeps
their limit at 0.001 mm and their meaning (red-first run: they pass on main
with 0.001 mm too). The retry path stays: a healed body that removed an edge
and is over the file's limit is still checked against its source topology.

**Cost to change.** One constant (`VERTEX_GAP_CAP_MM`) and the rule in
`VertexGapLimit::from_stated`. The pins in
`crates/kernel/tests/step_short_edge.rs` (`an_inch_file_*`,
`a_gap_over_the_stated_tolerance_is_refused_by_name`,
`a_loose_stated_tolerance_cannot_raise_the_limit_over_its_cap`) and the unit
tests in `step_vertex_gap.rs` name each bound.
