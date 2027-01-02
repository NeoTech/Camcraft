## #9687 - The rim of a gap shows an open sheet, also under a cover

**Decided.** The mesh of a stock is open when more than half of the facets on one edge
are at one place on the same side of it. `open_edge` asks this first, before `sheet` reads the ways to
the outside. The law is in `camcraft_geometry::geometry::edge_sides`.

A closed body has an even number of facets on an edge, and no two of them at one place:
each facet has a partner of its own body on a different side. At the rim of an open sheet
with two sides, against a closed block, three of four facets go down: the two sides of
the sheet and the wall of the block. The fourth is the top of the block.

**Why.** The laws of `sheet` ask from which places a way leads out. A plate over the whole
gap closes these ways: the ways turn at one height only, and a plate that touches the
blocks leaves no way at all. The rim needs no way out. What stands over, below or about the
gap has no facet on that edge, so it changes nothing.

**The second part.** `sheet` reads each group of bodies that shared edges link alone, and
then all bodies without such an edge as one more part. Each facet is in one part, so no
facet is asked two times. Bodies that no edge links are closed each alone, so a cover that only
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

**When two facets are at one place.** They are on one side (0.06 degrees), and not more than
0.0001 mm apart where the lower one ends: a tenth of the tolerance, only for rounding. The
weld has put the corners of the sheet and of the wall beside it on the same points. A wedge
of 0.03 degrees beside a block has an edge with three facets at nearly one angle, but it is
a body. Without the distance such a wedge was a new refusal, and with the whole tolerance
tapers of 0.06 degrees still were.

The facets that count must be at one place each with each other. A low facet can be at one
place with two tall walls that are not at one place with each other, as where two sharp
tapers start on one edge. This is a doubt, and it says nothing, so this law does not depend
on the order of the facets. The weld before it still does, as before, when two different
corners are within the tolerance: it keeps the first one. An edge with more than 64 facets
says nothing too. A needle counts as a partner only.

**The exception for closed bodies.** A closed mesh can be a new refusal under a cover if a
body is not thicker than the 0.0001 mm where a low facet beside the shared edge ends (parts
with steps near the tolerance), or if a facet is in the file three times. `sheet` has a like
exception without a cover: a body thinner than the tolerance (#9477).

**What an operation does with such a stock.** Before, a Drill from over all bodies posted on
each of the three rows. A Face did not: it cannot slice such a stock and says so. Other
operations were not run. Now the refusal is a problem of the program, not of one operation,
so it holds each operation that the simulation cuts with. What a wire, a torch or a jet cuts
is not read, as before (#9328).

**Known limit.** Some covers give the same facets as closed bodies. No law on the facets
without their direction can tell these apart, and bodies that overlap are a right stock, so they read as closed:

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
- A vote for the side with the most facets. Its answer changed with the order of the facets.
- Reading the whole mesh again after the groups. A loose body beside the group made the
  check take two times as long, and closed parts are closed together.
- Leaving out the bodies that share no edge with the sheet as the only repair. The bar above
  still hides the gap; #9477 dropped it for a like reason.

**Cost to change later.** Small: two functions behind `open_at`.
