## #9350 - The rapid law of the holder reads the shadow of each stock facet

**Decided.** The second reading of the law of #9001 (`rapid_stack_hits`) marks each cell of its lattice that a facet of the
raw stock comes over (`verify::rapid_shadow`). A marked cell is stock, beside the outline that is joined from 16 slices. The
outline stays, so no job that was held before posts now.

**Why.** The widest line of a block that leans, or of a round that lies, is between two slices. For the block of 60 x 60 on
its edge the outline ended up to 2.65 mm inside the metal, and a holder in that part posted.

**For each stock.** The facets are read also where the fidelity of the mesh is not known. The law then has no solid, and the
outline was all that it had.

**The stamp.** A path that the law can name reads Stale one time (`rapid-stack-each-facet-9350`) when the stock is not a
prism along the tool. An upright box or round has one section at each height, so its outline was right and its paths keep
their stamp. In a 3+2 plane that is not square to the setup the word is always written, because a stock can be judged as its
box there.

**Dropped.**
- More slices: the gap gets smaller and stays. With 64, the most that `slice` permits, the run of the issue held the block
  on its edge from 1 mm only.
- `geometry::stock_cover::footprint`: it is the convex hull, so a clear hop beside a hollow side would be held.
- A union of the projected facets as a `Region`: many polygon operations for each stock, and an answer that is no more exact
  than the lattice that reads it.

**Known limits.** `slice::project` has other callers with the same 16 slices. This change does not touch them. One is the
rapid law of the cutter, which has the same error (#9360). The mesh of a
round is inside the true circle (#9258, PR #9341), so a lying round is read to its mesh until that change is in.

**Cost to change later.** Low: one module and one field of `StandingStock`. A change of the reading needs a new stamp word.
