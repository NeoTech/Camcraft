## #4648 - The kernel 2D Pocket cuts the ring set of the old planner for each start side of a closed pocket

**What was decided.** Point 2 of #4648 (the ring set of a closed pocket
with an island). The ring guide has two new references,
`RingRef::Inner` and `RingRef::Outer`
(`crates/pathkernel/src/guide/choice.rs`, `guide/rings.rs`):

- `Inner`: the rings are the level sets of the distance from the inner
  walls of the cutter-centre area (its holes: the islands). `Outer`: from
  its outer walls. A level is the polygon offset of each start wall (the
  band of width `d` on the two sides of the wall), so the ring points are
  the points of the old planner (`level_rings.rs`, `level_pieces`).
- The stretches of a level on the other walls are not rings (open
  pieces stay). Each other wall is one closed wall ring, marked
  `MarkKind::Wall`. The clean-up rings count the wall rings as cut.
- An area with a stock edge, or without an inner or an outer wall, keeps
  the rings of all the walls (no change for a pocket without an island
  and for the rings round a part).
- The order stage (`order/side.rs`) reads the wall marks: each curve that
  is not a wall ring is cut before its deeper neighbours (its index rises
  from the start walls), and the wall rings are cut last. The deeper side
  of an open piece is away from the start walls (`start_walls`), not from
  all the part walls.
- The 2D Pocket recipe (`kernel_pocket.rs`, `guide_and_load`) asks for
  `Inner` for Inside and `Outer` for Outside on a closed area. Auto on a
  closed area keeps `Boundary` (the core-first plan of the old Auto).
  Round a part it keeps `Part`.

**Why.** The start side has the meaning that users know from the old
planner: Inside cuts out from the island, Outside cuts in from the outer
wall, and the other wall is cut last. With the rings of all the walls,
the kernel cut other rings at other places (#4648: island Inside, old 5
rings, kernel 8). Now each kernel cut of the island pocket lies on the
old ring plan (gap 0.0000 mm), in the same direction, for Waterline and
OffsetRings, Inside and Outside, climb and conventional.

**The named difference (the link order).** The move comparison of
`move_compare.rs` reads rings from the moves. On the island pocket with
Inside or Outside it still breaks, and only for the links:

- The old planner joins rings into one pass with a step link, and cuts
  the corner pieces ring by ring with lifts between them. The kernel
  links in its link stage: it chains the corner pieces of one corner
  (the chain order of #3934) and stays down where a link is proved. A
  stay-down link that runs back along a cut is read as a ring by the move
  reader.
- The kernel fits arcs to the island wall ring (an exact circle). The old
  planner cuts that wall as chords.

So the island Inside and Outside cases leave the move comparison
(`the_kernel_pocket_cuts_the_moves_of_the_old_planner`). The new pin
`ring_set::the_kernel_pocket_with_an_island_cuts_the_rings_of_the_old_planner`
compares at the plan. Each kernel cut must lie on the old passes within
`TOL` in the same direction. Each old pass point must lie on a kernel cut,
except a segment of an old pass from one cut to another (a link).

**Considered and dropped.**

- The sweep of the start walls as the distance (the field of `RingRef::Part`).
  It gives the same rings, but other polygon points: one ring round the
  island lost its exact circle in the arc fit (island Inside, ring of
  radius 12: 3 arcs old, 2 arcs and chords kernel).
- The start side read in the guide. Law 3 says that the guide reads no
  start side. The recipe selects the field, and the guide reads only the
  reference, as for `Part` round a part (#4652).
- A wall ring with the highest index and a rising sense. It would wait
  only for its near neighbours, and climb would reverse it (the uncut
  stock on the wrong side of a wall).
- The orientation of the loops in the order stage in place of the wall
  mark. The order stage does not know which field made the rings; the
  mark says it.

**Still open on #4648.** Point 3 (round a part, the kernel rings stop at
the stock edge) and point 4 (the place gap of the same ring: island
Auto, 0.0456 mm) are not in this change. The known-fail test keeps its
marker for the cases that are left.

**Cost to change later.** The field is one variant of `Field` in
`guide/rings.rs`; the order reads one mark kind in `order/side.rs`; the
recipe picks the reference in one match.
