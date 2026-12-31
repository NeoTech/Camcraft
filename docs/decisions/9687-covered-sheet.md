## #9687 - The rim of a gap shows an open sheet, also under a cover

**Decided.** The mesh of a stock is open when more than half of the facets on one edge
are on the same side of it. `open_edge` asks this first, before `sheet` reads the ways to
the outside. The law is in `camcraft_geometry::geometry::edge_sides`.

A closed body has an even number of facets on an edge, and no two of them on one side:
each facet has a partner of its own body on a different side. At the rim of an open sheet
with two sides, against a closed block, three of four facets go down: the two sides of
the sheet and the wall of the block. The fourth is the top of the block.

**Why.** The laws of `sheet` ask from which places a way leads out. A plate over the whole
gap closes these ways: the ways turn at one height only, and a plate that touches the
blocks leaves no way at all. The rim needs no way out. What stands over, below or about the
gap has no facet on that edge, so it changes nothing.

**The second part.** `sheet` reads each group of bodies that shared edges link, before it
reads the whole mesh. Bodies that no edge links are closed each alone, so a cover that only
stands over the gap is left out. This alone holds the three rows of #9687 too. The two parts
are both needed:

- a bar over the gap that ends at the ends of the blocks has edges in common with them, so
  it is in the group of the sheet. Only the rim shows this sheet;
- with a second storey of blocks on the first one, half of the facets at the rim are on
  other sides, and the rim says nothing. Only the group shows this sheet, under a cover.

**The place.** The place in the refusal is now the middle of a rim edge, where the facet is
missing. Before, it was a place under the gap, or a place on closed bodies far from it when
no place was free on its two sides (review of #9529). When only `sheet` finds the mesh, the
place is as before, but in the group of the sheet.

**No new refusal of closed bodies.** Two facets on an edge count as one side only if they
are also not more than the tolerance (0.001 mm) apart where the lower one ends. A wedge of
0.03 degrees beside a block has an edge with three facets at nearly one angle, but it is a
body. Without this second condition such a wedge was a new refusal. A needle counts as a
partner only.

**What an operation does with such a stock.** Before, a Drill from over all bodies posted on
each of the three rows. A Face did not: it cannot slice such a stock and says so. Other
operations were not run. Now the refusal is a problem of the program, not of one operation,
so it holds each operation that the simulation cuts with. What a wire, a torch or a jet cuts
is not read, as before (#9328).

**Known limit.** Some covers give the same facets as closed bodies. No law on the facets can
tell these apart, and bodies that overlap are a right stock, so they read as closed:

- a cover with exactly the outline of the gap, on its rim: the same facets as a closed
  block to the top of the gap and a closed block to the top of the cover. The end of a
  neighbour block with the outline of an open side is the same;
- a cover on the rim whose lower face is cut along the rim;
- a cover on a second storey, with all its edges on the edges of that storey.

The direction of the facets could show some of these. It is not read, for the reason in
#9328: a facet that faces the wrong way is no gap.

**Considered and dropped.**

- More heights for the ways of `sheet`. It holds the rows with a distance between the blocks
  and the plate, not the row with the plate on the blocks, and it costs time at each place.
- Leaving out the bodies that share no edge with the sheet as the only repair. The bar above
  still hides the gap; #9477 dropped it for a like reason.

**Cost to change later.** Small: two functions behind `open_at`.
