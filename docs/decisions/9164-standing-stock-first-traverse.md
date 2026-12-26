## #9164 - The first traverse goes over the stock that stands round an own block

**Decided.** The live first-traverse law reads the highest point of the stock
that stands in the setup, not only the top of the setup's own block. A program
whose clearance is under that point is held with `FirstTraverseLow`, and the
text names the height. The heights of the operation do not change.

**Why.** "Its own stock" in the hold of the setup before it takes only the
material over the new outline away. The rest stands round it to its old height,
and the program sim shows it. The first move of an operation comes from an
unknown X/Y at the clearance height, so all of that stock is in its way.

**Details.**

- Only the live law changes. The post and each display of the findings read it,
  also for a path that was generated before this change, so no stamp changes.
- Where the program sim refuses the operations ahead, the law reads the uncut
  blocks that the stock comes from, back to the last new block or the first setup
  that the program runs in. A refused carry does not end that way: the part goes
  with it. The height can be too high by what was cut off. A stock from a model
  behind a cut is such a refusal.
- A setup before the first cut that only probes, or that only an undercut tool
  runs in, has no cut that the rest counts. Its uncut block is read too. A setup
  that the program does not run in is not read: the program starts on the block
  after it, as the sim says. "Before" is measured from the setup that the walk of
  the sim starts in, not from the first cut of the document: a new block and a
  model inside another block move that start. When that setup takes the block of a
  setup before it, the sim starts on that block, so its uncut top is not read as
  well.
- A next block that is as wide takes the block before it down (#8911), so that
  block is then not read. "As wide" is proved for a box and for a model of a box.
  Each other shape reads as not covered, which is the safe side. A model is one of
  a box only when each facet is on a side of the box round it, the surface is
  closed, and the volume is the one of that box. The volume alone is no proof: a
  body inside another body counts two times and can stand for a gap.
- In a 3+2 plane the corners of the cells are read along the tool axis, the
  lower ends too, because an axis past 90 degrees points down. This can be too
  high by one cell of the grid.
- Where a rotary can turn the work before the first traverse, the same corners
  turn with it.
- The corners are kept by the digest of the program ahead, eight stocks at most.
  A refusal is not kept, so the refused walk runs again for each new read. The
  display keeps its own result until the document changes.

**Considered and dropped.**

- "Top of stock" of the operation reads the standing stock. The same height gives
  Top Z, and in the own block the lower top is the right one.
- One box round the two stocks. It puts material over the own block, and each
  correct rapid there would be refused.
- A clearance that rises by itself. It changes the posted program of a user who
  did not ask for it. The finding names the height, and the user sets it.

**Not covered.** A later move of the path that goes beside the own block (a lead,
a link) is not judged against the stock that stands there (#9175). A setup whose
turn to the next one cannot be read ends the way back over the blocks.

**Cost to change.** Small: one module, `operation/standing_top.rs`, three lines
in `operation/first_traverse_live.rs`, and `rest::standing_start`.
