## #9059 - The cuts of an earlier setup prove air when the tool axis stays upright

**Decided.**

- The sure grid of a carried setup (`app::rest::setup_sure`, #7236) now also
  cuts the operations of the earlier setups. It takes their moves, carries
  them through the turns into the frame of the last setup, and cuts them with
  the sure law (#6224): a cell is lowered only where one move covers it whole.
- An earlier cut counts only when all the turns after it together keep the
  tool axis on +Z: a shift, and a turn about Z by any angle. The cut of a
  setup that was since turned over, stood on its side or leaned is left out.
  So is an operation with a leaning tool, and a turning insert.
- Two laws read this grid. The rapid law for the shank and the holder (d6)
  lets F1 of the issue post: Setup1 cuts a wall down, and Setup2 hops low over
  its place. The advice on a deep plunge no longer names a plunge through air
  that an earlier setup cleared.

**Why.** The sampled columns of a carried stock prove no air, because a thin rib
can stand between two cell centres. The moves of the earlier setups are still in
the plan, and they do prove it. An upright cut stays an upright cut through a
turn about Z, so the sure law holds on the turned moves. Each cut that is left
out only keeps stock. The grid still starts at the top of a box that holds the
whole uncut stock.

**No stale rule.** The change only removes findings. A saved path keeps its
finding until the user generates the operation again. The stamp of a carried
setup already reads the path and the tool of each operation ahead, and the turns.

**Replaces** the row "F1 stays refused" of `9059-clear-hops.md`, and the limit
"the plunge law does not credit the earlier setups" of #7236.

**Dropped.**

- To lower the sampled columns by a margin: no margin finds a rib that is not in
  them.
- To credit the cut of a setup that was turned over: it is made from below, and
  it does not lower the top that the tool meets.
- The rapid law of the cutter on a carried stock: it holds the post, #7236 left
  it as it is, and this issue does not name it.

**Cost to change.** Small: one module in `app`.
