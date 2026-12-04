## #4652 - The start side of the kernel 2D Pocket keeps the old planner's order

**What was decided.** The main session chose option A (the maintainer's
away order): the kernel 2D Pocket cuts the rings in the order of the old
planner for each start side, and each ring keeps the uncut stock on the
side that climb or conventional asks.

The order stage (`crates/pathkernel/src/order/side.rs`, `senses`) now gives
each curve its own sense in the walk:

- A closed ring is a loop of a level area of the ring field. Each point
  of it lies on the front of the walls that it is nearest to: the inner
  walls (the holes of the cutter-centre area: the islands or the part) or
  the outer edge.
- A ring wholly on the front of the start side is cut first, from that
  side (its index rises along the walk). Each other ring is cut after
  them, from the deepest back to its wall (its index falls): a ring on the
  front of the other walls, and a lobe where the two fronts meet. When the
  walk reaches a lobe, the start-side rings round it are cut, so the uncut
  stock of the lobe is outside it.
- So Inside on a pocket with an island cuts the island ring first and the
  outer wall last. Outside cuts the outer wall first and the island ring
  last. A pocket without an island cuts its core first for Inside and its
  outer wall first for Outside. Round a part, Inside starts at the part
  and Outside at the stock edge; the old planner does the same.
- Auto on an area without a stock edge keeps the core-first order (the
  old Auto plan). A single ring index, an open piece, a row and a helix
  keep the old rule (`deeper_first`).
- The walk cuts all the curves of the first sense before the curves of the
  second sense, and a curve waits only for its neighbours of its own sense
  (`order/chain.rs`, `needs`).

Round a part with the stock known, the 2D Pocket recipe
(`crates/motion/src/machining2d/kernel_pocket.rs`) now asks for the rings
of the distance from the part walls only (`RingRef::Part`), not of all the
walls. This is the ring set of the old planner round a part (#3744: one
ring set; Inside from the part out, Outside the same rings from the stock
edge in). With the rings of all the walls, the lobes between the part and
the stock edge each started at their core with a new entry (fig8 Auto:
27 lifts against 18 of the old planner). With the part rings, the four
band cases of `k6_pocket` lift 0 times. The recipe picks the reference
from the area (round a part or not), not from the start side, so the
guide still reads no start side.

The direction rule is not changed: for each curve, climb puts its deeper
neighbours on the right when they come later, else on the left. With the
order of the old planner, this rule gives the direction of the old
planner.

This also fixes the band Outside start: the kernel read the whole ring set
of a band round a part as one sense (`deeper_first`), so Outside started
in the middle of the band. Now the stock-side rings start at the stock
edge.

**Why.** The start side has a meaning that users know from the old
planner. The kernel never reversed a ring against the stock (#4652,
comment of the issue-worker-high): it cut the rings in another order. A
change of the direction only would cut each changed ring with the stock
on the wrong side. The order change keeps the ring set of the guide (law 3:
the guide reads no start side, and the order stage only orders, restarts
and reverses).

**Considered and dropped.**

- The orientation of a ring as its front (clockwise: an island; counter-
  clockwise: the outer edge). A lobe where the two fronts meet is counter-
  clockwise, and Outside then cut it from the stock edge side: at its tip
  near the part the uncut stock was on the wrong side (read by the new
  law `start_side.rs`). The distance to the two sets of walls reads each
  lobe correctly.
- A lobe cut with the start-side rings (index rising). Its stretch on the
  other front has the uncut stock on both sides, and at its tip mostly on
  the wrong side. Dropped for the same reason.

- A ring field for each start side (distance from the islands for Inside,
  from the outer edge for Outside). It gives the old ring set, but the
  guide would read the start side through the recipe, and the change is
  larger (a new field, the wall rings cut last, the open pieces). The ring
  set stays a separate point of #4648.
- Option B: keep the kernel's start-side meaning (Inside from the medial
  axis) and read the #4648 pin against the kernel's order. Dropped by the
  decision: it changes what Inside and Outside mean to the user.

**The test change.** `move_compare.rs` compares the direction of a pair
only when the pair is one ring (place gap at most `SAME_RING`, 1 mm, half
the ring step of the cases). A pair farther apart is two rings of two ring
sets: it is a place breach already, and its senses do not compare (many
old "rings" there are open pieces joined by links, with a signed area near
zero). The new law `start_side.rs` reads each kernel ring directly: the
uncut stock just outside the tool disc must be on the asked side.

**Cost to change later.** The rule is in one function (`side::senses`) and
the walk's phase filter (`stage.rs`). A ring field for each start side can
replace it without a change of the walk.
