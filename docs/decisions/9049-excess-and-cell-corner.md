## #9049 - The holder law reads the corner of a cell, and its stale rule reads the model excess

**Decided.**

- The rapid law of #9001 (`sim::verify::rapid_stack`) keeps a grid cell when
  any point of it is in reach of the holder. The point nearest to the centre of
  the cell answers first. If it is out of reach, the four corners and the two
  ends of the trace are read.
- The stale rule (`stamp_9001`) lowers the tip by the excess of a coarse model,
  the larger one of the source and the stock, as generate does.
- A setup that carries its stock and declares a higher block reads the raw
  stock. The grid of the setup's own cuts starts at the top of the carried
  stock, so it is used only when that top is at or over the raw stock's top.
- The text of the salt changes. A path that was verified between the merge of
  #9001 and this change reads Stale one time.

**Why.** On a sloped rapid a corner can be nearer to the trace than the point
that the law read. The law could miss a contact of some thousandths of a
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

**Not covered.** In the carried setup with a higher declared block, what an
operation ahead cut in that setup is not credited, so a low hop there can be
refused although the wall is gone. That is the safe side.

**Cost to change.** Small: one function in `sim`, one test of the grid in
`rapid_stack.rs` and one line in the stamp.
