## #9258 - A low rapid reads an uncut round stock to its true circle

**Decided.** The law of #9001 (`rapid_stack::judge`) reads a round stock that no operation has cut as the polygon **round** the
true circle, and not as its mesh, the polygon **in** the circle. `geometry::stock_cover::round_cover` makes that solid: the same
32 sides, wider by `1 / cos(pi / 32)`, with the two flat ends where they are. `operation/round_cover.rs` puts it where
`effective_stock_facets` puts the mesh, so a setup that takes the round reads the round, whatever block it declares itself.

- The top of the stock that the law reads is the higher one of the old top and the top of the new solid. For an upright round
  they are the same. For a round that lies, or in a 3+2 plane, the true top is over the mesh.
- Copies of a pattern folder: the mesh still decides which copies share one block, because two wider solids can meet where the
  rounds do not. The path is then read against the wider solids.
- A stock that is judged as a box (`Carried`, #8770) stays as it was. `Carried` adds its own mesh error.
- Stamp: an operation on a round that the law can name reads Stale one time. A box keeps its stamp.

**Why.** The middle of a side of the mesh is 0.24 mm inside the circle at 100 mm and 0.72 mm at 300 mm. A holder in that gap is
in metal, and the job posted with no finding.

**Dropped.**

- The mesh error in `model_excess`. That number also lowers the tool, so a holder 0.1 mm over the flat top would be held. Where
  an earlier setup cut the round, the error would count two times.
- `verify::RoundStock` of #9316, which reads the circle from the outline of an upright round for the rapids of the cutter. It does
  not read a round that lies.

**Cost.** At a corner of the mesh the wider solid stands up to 0.24 mm past the circle at 100 mm (0.73 mm at 300 mm). A hop that
is clear by less than that there can be held. This is the safe direction, and the carried stock has it already.

**With #9350.** The shadow of each facet reads the wider solid too, so a round that lies is read to its true front. The test of
#9350 for a lying round of 300 mm had a hop 0.3 mm clear of a corner of the mesh. It is held now, by the cost above. The test
states that hold at 0.6 mm and the clear hop at 0.8 mm.

**To change later.** The solid is made in one place. More sides make the hold at a corner smaller.
