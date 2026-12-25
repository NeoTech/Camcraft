## #9049 - The holder law reads the corner of a cell, and its stale rule reads the model excess

**Decided.**

- The rapid law of #9001 (`sim::verify::rapid_stack`) keeps a grid cell when
  any point of it is in reach of the holder. The point nearest to the centre of
  the cell answers first. If it is out of reach, the four corners and the two
  ends of the trace are read.
- The stale rule (`stamp_9001`) lowers the tip by the excess of a coarse model,
  the larger one of the source and the stock, as generate does.
- The stale rule starts at the first shank or holder band that is wider than the
  cutter, as the law does, and not at the end of the flutes. The Thread of the
  shipped example `2d/hole-work` read Stale for a shank that the law never
  reads. A tool with a drawn neck or body still starts at the end of its flutes.
- A fine bore always reads Stale one time. Its shift off the wall is a rapid at
  the bottom of the hole, so its Retract does not bound it.
- A setup that carries its stock and declares a higher block reads the raw
  stock. The grid of the setup's own cuts starts at the top of the carried
  stock, so it is used only when that top is at or over the raw stock's top.
- The text of the salt changes.

**Why.** On a sloped rapid a corner can be nearer to the trace than the point
that the law read. The law could miss a contact of some hundredths of a
millimetre. The stale rule kept a saved verdict in a band as wide as the excess
(at most 0.015 mm). In the carried setup a holder went through the wall of the
declared block with no finding.

**Dropped.**

- A larger radius of the band: it can refuse a holder that is clear.
- A fixed 0.015 mm in the stale rule: it makes exact projects stale for no
  reason.
- `judged_material` in the stale rule: it copies each facet at each digest.
- A raise of each column of the carried grid to the declared top: the cuts of
  this setup are then lost or must be swept again. The case is rare.
- The depth of each hole in the stale rule of a fine bore: a wrong depth keeps
  a wrong verdict, and one more Generate is cheap.

**Not covered.** These jobs are clear and are refused, which is the safe side:

- a low hop over a wall that an earlier setup cut down, or that an operation
  ahead cut down in a carried setup with a higher declared block;
- with no grid ahead, a hop over a stepped block whose high side this path cut
  down, because the raw stock's top is one number for each band;
- an angled hop that is less than one cell clear of the block, where the grid
  ahead reaches out over the edge.

A boring bar with a nose radius is not read by the law, as on `main` before it.
These are a follow-up issue.

**Cost to change.** Small: one function in `sim`, one test of the grid in
`rapid_stack.rs` and a few lines in the stamp.
