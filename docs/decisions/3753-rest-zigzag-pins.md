## #3753 - Rest rings and Zigzag closing rings: pin first, then three slices

**What was decided.** The work of #3753 goes to `side/path-kernel` in
three slices:

1. Pins (this PR). Two tests in the `machining2d` suite of
   `camcraft-motion` record the old planner's output on side/path-kernel
   47e1bd173, as golden CL files:
   - `rest_rings_unchanged_by_the_shared_planner`: the rest pocket with
     Waterline (climb and conventional), Auto and Offset rings, and the
     rest pocket with a "Do not touch" zone. This reaches
     `rest_rings::rest_passes` through its two callers in
     `pocket_avoid_level.rs`.
   - `zigzag_closing_ring_unchanged`: the Zigzag pocket with an island
     (climb and conventional), the Zigzag rest pocket and the Zigzag
     pocket with a "Do not touch" zone. This reaches
     `pocket_zigzag::rest_passes` through each of its callers.
   No production code changes.
2. Rest machining on the kernel: the rest area becomes one input of the
   shared ring set. The old route keeps its output (pin 1 stays green).
3. Zigzag on the kernel: the closing ring is ring k = 0 of the shared
   ring set. The old route keeps its output (pin 2 stays green).

**Why.** The issue asks for "identical output". A pin recorded before any
code change is the only proof of that. The two old functions share one
name and one caller (`pocket_avoid_level.rs`), and one PR for the two
changes would touch that caller two times. Small slices keep the review
under the safety floor short.

**Dropped.** One PR for all of #3753: too large for one review, and the
pins would be recorded on a head that already holds the change. App-level
NC pins: the app goldens of the Zigzag pocket already exist
(`pocket_zigzag_plate_with_island.nc`), and the motion CL is the layer
that the slices change.

**Cost to change later.** Low. The goldens are recorded again with
`WRITE_GOLDEN=1`; a moved reading needs old -> new and its cause in the
PR body.
