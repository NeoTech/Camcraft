## #9335 - The cutter's rapid law reads the true round of a bar that lies on its side

**What was decided.** Law (d) (`RapidInStock`) reads a declared round that does
not stand upright at its true round. #9289 did the same for an upright round.

- The outline that the law read is a union of 16 slices. On a bar that lies, no
  slice is at the widest line, so the outline is narrow by 0.31 mm at 100 mm also
  with a corner of the mesh there (the issue says that it is exact there: it is
  not). With a side of the mesh at the widest line, the error of the mesh comes
  on top of that.
- `RoundBar` (`verify/round_bar.rs`) finds the bar from the mesh itself: two hubs
  on the axis, and two rings of points at one distance from it. It works in the
  frame of the path, so a 3+2 plane beside an upright round has it too.
  `VerifyContext::round_bar` holds it.
- The bar has an exact height over each point. A sample of the cutter in the bar
  is judged at that height, beside the reading of the outline and not in its
  place. So no rapid that was held before is clear now by this reading, and a
  cutter that is over the round or 0.05 mm beside it stays clear.
- With a side of the mesh on top, the bar is 0.24 mm (100 mm) or 0.72 mm (300 mm)
  higher than its mesh. A hop in that metal is held too.
- The sampling, the solid for the re-reads and the wider read of a rapid down on
  the grid of the cuts ahead follow #9289. The solid has 512 sides, because the
  mesh made wider would hold a cutter that is clear over the round.
- Where the stock is the source of the operation, no stock is judged beside it. The
  re-read at Clearance then had the mesh alone and cleared a hop in the metal over
  it (found by a pre-read of the PR). It gets the solid of the bar there too. The
  re-read of a rapid down gets none there, as before, so it clears no more.
- The re-read of a rapid down on the grid of the cuts ahead takes the disc of the
  tool alone only where the contact is deep **and** the centre of the tool is in
  from each end of the bar by one cell diagonal. The bound that says "deep" knows
  no ends. Past an end face it cleared a drill 0.42 mm in uncut metal (found by a
  pre-read and the first review of the PR).
- A stored path on a declared cylinder that does not stand along the tool, with a
  tip height under the true top, reads Stale one time (`stamp_9335`).

**Why.** The error is in the reading of the stock, so the correction is there.
The radius of the tool, the heights and the other laws do not change.

**Considered and dropped.**

- More slices, or one at the widest line: it corrects the outline and not the
  mesh, and it changes each operation that reads an outline.
- The outline made wider to the true shadow, with the one top of the stock: it
  holds a hop that is over the round and beside the mesh.
- The bar from the document (diameter and place): the stock that is judged can be
  a different one, for example the box over a carried stock.
- A finer mesh for each round stock: as in #9289.

**Limits.** The end faces of the bar are read at the samples of the footprint, as
the corners of a box are. A round that comes from a setup before with a cut there
is judged as a box over its grid (#9336). A rapid down that is in the round by
less than one cell diagonal is held also where a cut ahead opened that place, if
the cut is not wider than the tool by about one and a half diagonals (#9337). The
same is true at each depth where the centre of the tool is past an end of the bar,
or less than one diagonal in from it. This is on the safe side. The laws for a feed and for the shank and the holder read the mesh as before (#9258).
A rapid with a leaning tool that law (d) holds is read again by `rapids_posed`,
where the operation has a model. That reading takes the axis of the tool and the
outline of the mesh, not the bar, so it can clear a contact of the rim.

**Cost to change later.** Small: one module, one field and one salt.
