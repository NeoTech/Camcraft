## #10249 - An island with a broken outline is a wall for the cut round it

**Decided.** The cut of a closed DXF chain, Inside or Outside, also stays clear of an
outline that has a gap, a branch or a crossing, or that is drawn on two layers: an
island in the window that is cut, a window round the part that is cut, and a part
beside it. It uses the rule of
#10214: a clear path is kept move for move, a path that cuts into the outline is
planned one more time, and if that has no room the operation refuses. The refusal
names the layer, the fault and its place in the drawing.

An open line that is no outline changes nothing, and it gives no note.

**Why.** The walls of #10214 were the closed chains only. An island with a gap of
0.5 mm is an open chain, so the default Plunge entry went down in the middle of it
and the job posted.

**What is a broken outline.** Lines that go round. The reading is by the joints of
the drawing, over all layers:

- Take off each free end that leads nowhere. If a loop is left, the lines joined to
  it are an outline. A line that only goes back over itself is no loop.
- A free end that stops within 1 mm of the next end leads on to it, when the line
  behind it is at least 3 times as long as the gap. Two free ends that point at each
  other, as at an open corner, do so within 5 mm.
- Three things that also end near each other do not lead on: the two strokes of an
  open arrowhead, two lines of a hatch, and the legs of a small angle that go past its
  arc (there the line must be 10 times as long as the gap).
- One open chain with a wider gap is an outline when it turns through a half turn or
  more and its ends are nearer to each other than half of its length. This is the
  square with one side missing.

The gap is closed with a straight line, and that line is a wall too: the tool must
not go in through the gap.

**What does not count.** Centre lines and centre marks, dimension lines with their
arrowheads, leaders, hatch lines, a line to engrave, and a line that touches the
picked wall. Of a broken outline, only the part in the air of the cut counts. So the
wall of the cut drawn a second time with a gap is no wall. An open chain that is
picked by itself is cut on its line, so it is no wall either.

**A plunge in a large island.** The check of #10214 read the distance to the lines
only. In an island larger than the tool, a second plunge of the last pass can go down
and up again and never come near a line. This also happened with a clean island. The
check now reads the ends of each cutting move against the inside of the contour too.

**What refuses now, and posted before.** A cut with less room than the tool diameter
between its wall and a broken outline. The clean outline refuses there already.

**Saved paths.** A contour with a broken outline in its air reads Stale one time. A
contour with a clean neighbour reads Stale one time also, for the plunge above. A
plate with its holes keeps its stamp.

**Known limits.** These still are open lines:

- An outline with a whole side missing where the two ends are far apart: two sides of
  a triangle, or a rectangle without one of its long sides.
- An outline of loose lines with gaps of more than 5 mm, or of more than a third of
  its lines, at two or more corners.
- Text, hatches and dimensions of the drawing: the import does not read them.

**The numbers.** Random drawings, old code against new code, with a separate reading of
the posted G-code. "Clear" is the tool radius from the true outline.

- 1555 drawings with a broken outline: the tool cut into it in 158 before, and in 3 now.
  All 3 are a missing side, the first of the known limits.
- 300 windows with open lines only (17 kinds, from centre marks to hatches): each kept
  its moves, and none refused.

**Dropped.**

- Each open line is a wall: the centre lines of a hole go through its middle, so each
  hole with a centre mark would refuse.
- A refusal for each drawing with a fault: a line with a branch far from the cut
  would stop a right job, and the user often cannot repair the drawing.
- A note only: the job would still post and cut into the island.

**Not in this change.** Pocket and the other area cuts clear an island that is not
picked, clean or broken, and they refuse a broken one that is picked. Slot, Chamfer,
Engrave and V-Carve follow the picked lines and do not read the others.

**Cost to change later.** Small. The rule is in `sketch_chains/broken.rs` and
`broken_graph.rs`, with the numbers at the top.
