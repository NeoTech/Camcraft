## #4636 - Path kernel: a sub-cell of the load raster is cleared only when the tool disc holds all of it

**Decided.** `Stock::clear` of the load law (`crates/pathkernel/src/load/law.rs`)
clears a sub-cell only when the whole sub-cell is in the tool disc (its four
corners; the disc is convex). The chord of each sub-row is the chord on the
edge of the row farther from the disc centre (`sqrt` only, as before). The
cell side of the raster now keeps the cell count at most `MAX_CELLS` (4e6),
with the rounding up and the margin cell of each side included. So one
raster holds at most 32 MB (`MAX_RASTER_BYTES`). A caller that reads its
raster one time (`LoadControl::None`, the trace read) uses `read_into` and
makes no copy. The modes that read one raster more than one time keep the
copy for each read: at most one raster more.

**Why.** With the centre rule of #4615, a sliver narrower than one sub-cell
(h / 8) can lie between two sub-cell centres, and the two cuts clear it. The
third cut down the sliver then reads zero load. With the whole-sub-cell rule,
each sub-cell that touches material outside all discs keeps its bit, so a
sliver of any width stays in the raster. The read can only be too high,
never too low, as the #4555 boundary marks and the unknown-cell rule. The
bias is at most one sub-cell at the edge of a cut: D / 320 at the default
cell. The #4615 decision rejected the conservative rule at the cell level
for a bias of about 0.7 cell; at the sub-cell level the bias is 8 times
smaller. The old cell side `max(r / 20, sqrt(w t / MAX_CELLS))` let a long
and thin area make about 4.06 million cells (10 000 x 10 mm, r = 1) and up
to 3 times `MAX_CELLS` in the limit, because `count` adds one cell and
rounds up on each side.

**Dropped.**
- "Unknown engagement" for a sliver below the raster step: the read cannot
  tell such a sliver from no material, so it would have to say "unknown" at
  each rim of each cut.
- A wider word (16 x 16 sub-cells): 4 times the memory, and a sliver
  narrower than the new sub-cell is still lost.
- A read with no copy for the modes that read one raster many times (an
  undo log of the cleared words): a full pass clears about each word, so
  the log is larger than the copy.
- A smaller `MAX_CELLS`: a coarser cell on each large area and new readings
  for no gain in the issue's case.

**Cost to change.** The K3 readings can move by the bias above. Each sub-cell
at the edge of a swept path keeps its material, so a later cut beside it
reads a little more ae. One K3 reading moved: the disc, Outside, with
constant engagement, `[348, 122, 85]` -> `[350, 122, 87]` (the two moves
above the limit that #4615 took away come back). The other K3 readings
keep their values.
