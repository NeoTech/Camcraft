## #9649 - camcraft-sim check: a rapid out along the tool axis reads the end of the cutter

**Recommended default, taken unattended** (AGENTS.md "Autonomous Work
Law"). The maintainer can overturn each point below. #9571 is the same
defect.

- **A rapid that takes the tool out along its own axis reads the end of the
  cutter as it is**: the sphere of a ball, the corner circle of a bull nose
  and the cone of a drill. Before, only a drill that went straight up had
  this read (#2588). Each other tool was read as a full disc at its tip, and
  that disc is in the material that a round end leaves. So the way out of
  each cut of a ball or a bull nose was a FAIL. The stock engine cuts with
  the same end, so the read and the cut agree.
- **Why this read hides no collision.** On the way out along its axis, the
  tool passes only the space over its end at the start of the move. The read
  at the start of the move has all of that space. A tool whose end stands in
  material at the start is a FAIL, as before.
- **Each other rapid reads the full disc, as before**: sideways, down, or up
  and sideways in one move. That read can only report too much. It also
  reports a rapid along a slot that a ball cut, at the depth of the slot.
  Dropped: the real end for each rapid. The read has points along the move,
  one cell apart, and it accepts one cell of material. A thin rib that a
  round end meets between two points is then easier to miss.
- **The first move with no known start reads the full disc.** With no usable
  `--start` the check lets that move stand at its end. But the tool comes
  there from a place that is not known, so the move is not a way out. This is
  also the rule for a drill, which had the read of its cone there before.
- **The limit of the read.** The outer ring that is read is one cell inside
  the rim, and a round end is steep there. So more than one cell of material
  can stand under a round end with no finding. For a straight wall and a
  10 mm tool at the default cell (0.625 mm), the most is 2.1 mm for a ball,
  1.2 mm for `corner=2` and 1.4 mm for `point=118`. A flat end has 0.6 mm. A
  smaller `--cell` makes this smaller. This is accepted: the tool came to that
  place by a feed that cut the material, or by a rapid that was read with the
  full disc. After a turn of the A axis the way out can be the first read of
  that place, and the report names the turn as not judged.
- **The same rule at an A index (#5120).** The axis of the move is the tool
  axis in the part frame. The read of the column along that axis starts at
  the end of the cutter. Before, the cone of a drill was not read there, so
  each drill that left its hole at an index was a FAIL. This was also so for
  an upright cut after a cut at an index.
- **The holder law, the entry check and the check of a stopped spindle do not
  change.** The shank and the holder are cylinders over the flute.
- **Not done here:** a tool that is not a cylinder and has no word in the T
  map (#9577), and a rapid back down a hole that the tool made.
