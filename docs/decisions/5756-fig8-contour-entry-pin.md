## #5756 - The fig8 2D Contour pin takes the arc ramp of #5439

**What was decided.** The row `FIG8_CONTOUR` of
`crates/app/tests/offset_pass_start/kernel_laws_fig8.rs` records
`ramp 1 helix 2` in place of `ramp 3 helix 0`. No source file changes.

**Cause.** A bisect of the merges from `307323f10` found merge #5463
(#5439): its first parent `186709b06` gives the old row, and `2c7da2b46`
gives the new one.

**Why the new motion is intended.** #5439 asks for a ramp that uses the air
of the lead-in first and that posts arcs as arcs. The two entries named
"helix" are the same fallback ramp, not a helix about a free centre: the
measure counts each descending arc move as a helix. #5463 changed the same
word in the motion tables of `kernel_laws`; this heavy table was missed.

**Checked before the pin changed.** A script of our own, not the law measures
of the test, read the path of `186709b06` and of `b31b4cabf` against the
facets of `fig8.step` (flat tool, radius 4, a sample at most each 0.1 mm,
stock as the box of the part on a 0.25 mm grid).

| Check | Old path | New path |
|---|---|---|
| Moves (of them arcs) | 20727 (19) | 117 (45) |
| Largest reach of the tool into the part, entry moves | 0.0057 mm | 0.0044 mm |
| The same, cuts at a level and rapids | 0.0057 and 0.0042 mm | 0.0057 and 0.0042 mm |
| Rapid into remaining stock | none | none |
| Largest descent angle of a feed move | 3.000 deg | 3.000 deg |
| Largest axial depth that one entry sample takes | 17.0 mm | 9.5 mm |
| The 32 cuts at a level, and the notes | - | identical |
| Remaining stock at the end | - | the same on each cell |

The readings below 0.006 mm are the same on the unchanged cuts at a level:
they are the facets of a curved wall.

**Limits.** One part, one tool, one operation. No holder, no fixture, no
machine run. The angle of an arc is read on the arc length.

**Considered and dropped.** To change the motion back to chords: #5439 was
that defect. To count an arc ramp as a ramp in the measure: the motion
tables of #5463 already record the word "helix"; a change of the measure
moves those tables too.

**Cost to change later.** Record the row again.
