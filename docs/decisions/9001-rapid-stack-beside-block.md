## #9001 - A holder or a shank beside the block on a low rapid holds the post

**Decided.**

- A new verify law (d6), `sim::verify::rapid_stack`, reads each shank and
  holder band wider than the cutter on an upright rapid that travels in XY.
  It names the rapid with `ShankHit`, the word that law (c) has for a feed at
  that place, and the post refuses it.
- The raw solid is read first, with no grid. A band that is clear of the raw
  block, or over it, is clear. The stock that stands is read only for a rapid
  that is left.
- The stock that stands at a cell is the lower of what the program ahead left
  and what this path cut before the rapid. The program ahead is read on the
  grid whose columns bound their whole cells (`PriorCell::sure`), then on
  `setup_sure`, then as raw stock.
- A 3+2 operation is read against the raw stock, as law (d) reads its cutter.
- A saved path is stale one time (`stamp_9001`) if its holder or shank can ride
  under the stock top.

**Why.** Law (d) reads the cutter's disc inside the outline. A drill that hops
beside the block has its cutter in air, so no law read the holder that goes
through the wall beside it. The raw solid comes first because a grid cell
reaches out over the block's edge, and a holder 0.5 mm clear of the block must
post.

**Dropped.**

- `RapidInStock` with a wider disc: its text names the cutter, and the
  operator must change the stack or the retract, not the cut.
- The centre-sampled grid of the program ahead: it can miss a wall thinner
  than a cell, and then a collision passes.
- A larger pad of the outline in law (d): the band's own height is lost, and a
  narrow stack would be refused.

**Not covered.** A vertical rapid down beside a wall is not read by this law.
In a 3+2 operation, what the program ahead cut is not credited, so a low hop
there can be refused although the wall is gone. That is the safe side.

**Known limits.** The law refuses two kinds of correct job that posted before.
The two are on the safe side, and a Retract plane that takes the holder over the
top of the stock is the way round them.

- A low hop over a wall that an earlier setup removed (#9059, #9092).
- A straight hop in a channel that an operation ahead cut, when the air beside
  the holder is less than about one grid cell (#9141). The sure grid keeps a
  whole cell when a part of it stands. On a block of 100 mm, 0.2 mm of air is
  refused and 0.5 mm posts. On a block of 1200 mm, 0.5 mm is refused and 1.0 mm
  posts.

**Cost to change.** Small: one module in `sim`, one call for each branch in
`generate.rs`, and one stamp.
