## #9328 - A stock from a model with an open mesh holds the post

**Decided.** A program whose stock is a model with an open mesh does not post.
The new clause `setup_stock_open` reads each stock that the simulation goes
through, and it names the setup, the model and the place of the gap. The one stock
of a document without setups is read too. So is the block of a setup that the program
only probes: `standing_way` reads what stands of it beside a later stock. The mesh is closed when each edge has an
even number of facets, and no edge has all its facets on the same side
(`pick::winding::open_at`). Equal facets are counted each, or one time, for the
whole mesh: each way alone shows a closed surface. Gaps up to 0.001 mm are closed
first. The direction of a facet is not read, because the simulation does not read it.

**Why.** The columns of the simulation come from the facets. Under a gap a column
has no material, so after one cut the checks see air where the block stands. The
bounds of the stock show the block, but only the first operation is judged on them.

**Considered and dropped.**

- To count the directions of an edge (each edge the same number of times in its
  two directions). It held a stock with a facet that faces the wrong way, where no
  material is missing. The V-Carve suite has such a stock, and it must post.
- To fill the gap in the simulation up to the bounds. It is a guess of what
  stands there. A casting with a low side then gets false material, and the
  stock of the user changes silently.
- `is_closed` of #9252 as it is. It reads each body alone, and it can refuse
  bodies that share an edge. Here only the sum of the bodies counts: the highest
  facet of a column is the top of the stock, also where closed bodies overlap.
- To read only the gaps that are seen from +Z. A later setup can turn the part,
  and a gap in a side is then in its top.
- To hold only a program with a rapid over the gap. The cuts under the gap are
  not known, so no rapid near it can be judged.

**Known limits.**

- Refused more than necessary: a usable mesh with a gap that no tool comes near.
  The way round is in the line: a repaired mesh, or a box or a cylinder as the stock.
- Two bodies that miss the same facet, with different walls at its rim, read as
  one closed shell. Without the directions nothing shows the difference.
- An open sheet with two sides passes when its two sides are curved and have
  different diagonals: the facets at the free edge are then not on the same side.
  It passes also when each part of its free edge has a needle (a facet with a
  height up to 0.001 mm). A needle is not read for a fold, because exporters
  close a T-vertex with one, and its side is only rounding.
- A mesh that has a facet two times, and also two bodies with an equal facet, is held.
- So is a closed mesh with a facet two times, one of them turned, and a T-vertex on
  an edge of that facet. The weld reads the directions, and it does not split that edge.
- A program that the simulation does not cut (a wire, a torch, a jet) is not read.
- The import of the model gives no note. The line comes at the post check.

**Cost to change later.** Small: one clause and one function.
