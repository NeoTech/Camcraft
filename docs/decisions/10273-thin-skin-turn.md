## #10273 - A thin skin left by a small turn stays metal

**Decided.** A setup that is turned by a small angle, not a quarter turn, can
cut a slot and leave a skin thinner than the grid. The next setup keeps that
skin as metal, with the same allowance as a skin cut by a setup that is not
turned. A path stored before this repair reads Stale once and does not post.

**Why.** The table in the issue posts a 0.02 mm skin and a 0.04 mm skin, and
holds a 0.1 mm skin. The slot is parallel to the turned setup's own Y, so the
wall meets the blank at the setup's yaw (0.02 degrees in that table). A rapid
through the thin skin had no finding.

**Details.**

- The exact read of a tilted turn kept the columns and dropped the cut record.
  The thin-metal search reads that record, and the turn into the next setup has
  not cut yet, so the skin was only columns. No column centre met it. The record
  now stays, and only for that search: it is inactive, it is not a continuous
  history, and a cavity stays filled. A side turn keeps its own history. A miss
  of the read budget keeps the same search record, so that path is not blind.
  That record does not clip the columns, so the hull's volume stays the hull's.
- The covering body and the folded features copy that record. Without the copy
  the search would see a fresh grid and miss the skin again.
- Two walls that meet just past the blank were not a rib. The old test treated
  a determinant above one millionth as a real crossing, and a yaw of 0.02
  degrees is past that (the sine is about 0.00035). The walls are close, so a
  determinant at or under one thousandth is a rib too. That is about 0.057
  degrees. Metal that is air is still dropped, so a rib place outside the solid
  does not become a feature. A yaw much larger than that, on a skin whose gap
  changes along the wall, still needs a sampler that follows the taper. This
  repair does not add one.
- A place on the high X or high Y edge of a search cell was in no cell: the
  span was half-open, and the last cell of the blank has no neighbour. The last
  cell now keeps that edge. An interior cell still leaves it to the next cell.
  The cells of the search are not the dexel grid.
- The salt is the one already used for a tilted carry (`stamp_9351`), plus the
  bytes of this repair. A quarter turn is a different carry, so it does not
  take the salt. A path from before the repair is stale until it is regenerated.

**Considered and dropped.**

- Leaving the tilted body active, so the record is a continuous history. That
  un-fills cavities. The search flag keeps the columns and still feeds the
  thin-metal search.
- Treating every small yaw as an exact parallel. A yaw past about 0.057 degrees
  does not stay inside a rib of constant width. Widening the constant without a
  pin would count metal that the walls do not hold.
