## #9059 - The rapid law reads the raw stock's own facets in each cell

**Decided.**

- Law (d6) (`sim::verify::rapid_stack`) counts a grid cell only for the part
  of it that the raw stock fills over the bottom of the holder or the shank.
  It cuts each facet of the raw solid to that height and to the square of the
  cell (`rapid_stack_facets`). Before, the whole square counted, and one top
  stood for the whole band.
- Two clear hops now post: one over a step in the block that this path cut
  down (F2 of the issue), and one that passes the corner of a wall by less
  than a cell (F3).
- The reading needs a closed solid with a known chord, as the first reading of
  the law does. Without one, and past 4 million cells, the old reading stays.
- **F1 stays refused** (until `9059-carried-air.md`): Setup1 cuts a wall down, and Setup2 carries that stock
  and hops low over it. The program ahead of a carried stock has no sure grid.
  The cuts of the earlier setup are read at the centre of each cell, so a rib
  between two centres is not in them, and they prove no air (#7236). A refusal
  is safe. The user can use a higher Retract, or make the two cuts in one setup.
- The held lean of a rapid with no axis stays with #9056.

**Why.** Over a point where a closed solid stands higher than a height, a facet
of it stands higher than that height. So the parts of the facets over the
holder's bottom are together the whole plan of what can meet it. Nothing that
stands is left out, and nothing past an edge is added.

**No stale rule.** The change removes refusals. A saved path that has one keeps
it until the user generates the operation again. The nearest point of a part is
a new place where the cuts of the path are read, so in theory a thin sliver of
the path's own cuts can now be named. `stamp_9001` and `stamp_9059` cover each
such path, and none of these changes is in a release.

**Dropped.**

- A finer grid: it makes the error of F3 smaller, not zero, and it costs time.
- One top for each cell from the highest facet near it: a cell on a step still
  reads the high side.
- To credit the carried cuts of Setup1 for F1: that needs a sure grid through
  a setup change, which is a law of its own.

**Cost to change.** Small: one module in `sim`.
