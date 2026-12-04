## #4648 - The kernel 2D Pocket cuts the arcs of the old planner; OffsetRings compares by its ring step

**What was decided.** Two parts of #4648 (point 1, and the OffsetRings
cases of point 3). The ring set of each start side stays open on #4648.

1. **Arcs.** The converter (`crates/motion/src/kernel_emit`) has an arc fit
   that the op asks for: `emit_levels_fitted(levels, heights, feeds, fit)`.
   With `Some(tol)`, a cut at one depth without an exact circle becomes
   arcs where its chords fit one within `tol`. The fit is the fit of the
   old planners (`machining2d::fit_arcs`), so each arc ends on a plan
   point, a vertex stands at most half of `tol` off its arc, and each chord
   is within `tol` of it. The 2D Pocket on the kernel asks for
   `ARC_FIT_TOL` (0.01 mm) for Waterline and OffsetRings, as
   `pocket_emit.rs` does for the old planner. `emit_levels` keeps the
   chords (`fit = None`): no other op changes.
   A fitted arc stands up to `tol` off the plan's chords. Where another
   feed runs along the same chords (the kernel's stay-down links run back
   over the open ring pieces round a part), the two lay on one another as
   chords, but the arc crosses the feed: the verifier's crossing law read
   410 crossings on the disc band. So the converter reads the crossing law
   on the fitted path (with the chords of `tol` and of a quarter of it),
   and each cut whose arc crosses a feed keeps its chords. The other cuts
   keep their arcs. The crossing reading of the band cases stays 0.
2. **OffsetRings.** The kernel OffsetRings holds the asked load with its
   load stage (`LoadControl::constant`, `Reach::Rings`): one spiral for a
   closed Inside pocket, else inserted rings where a ring reads above the
   load. The old OffsetRings cuts the plain rings at the ring step
   (load x diameter). This difference is kept. The move comparison
   (`move_compare.rs`) compares an OffsetRings case with the kernel
   Waterline at the same ring step: that is the kernel OffsetRings without
   its load stage. The load stage has its own laws (`k3_*` in
   `kernel_laws`, the load laws of `crates/pathkernel/tests/laws`).

**Why.** The old planner posts G2/G3 on each ring that its fit takes; the
kernel posted chords (about 38 G1 moves for each ring round an island).
That is a longer program and a slower machine motion for the same cut. The
fit at the converter is the place with the XYZ moves, and it is the same
fit and the same tolerance as the old planner, so it moves the tool
nowhere the old program did not. The plan's points, proofs and links do
not change: an arc ends on a plan point, so the next link starts where the
cut ends.

The load stage of OffsetRings is the kernel's design (#3933, the spiral;
the ring inserts of `load/rings.rs`): it removes lifts and holds the load
that the user asks. To compare its moves with the plain old rings would
read each spiral turn and each inserted ring as a breach, and would not
show if the ring set under it is the old one.

**Considered and dropped.**

- Exact-circle pieces in the guide (an arc per stretch of a pathkernel
  `Curve`). The `Curve` holds one circle for the whole curve, the helix
  and bore rings use it, and a change of the type reaches each stage. The
  fit at the converter gives the same moves with no change of the plan.
- An arc fit for each cut of each op. Each op has its own fit rule in the
  old planners (none for Zigzag, a quarter tolerance and a proof for
  Adaptive), so the op asks for it.
- OffsetRings without the load stage on the kernel (the old plain rings).
  This removes the spiral and the load control that the kernel adds.

**Readings** (`move_compare::the_kernel_pocket_cuts_the_moves_of_the_old_planner`,
breaches over `TOL` by kind, Waterline, base -> this change): the
"chords" count of the island Auto case 6 -> 0, of the disc Inside case
11 -> 4, of the dog bone Inside case 11 -> 4. The "chords" breaches that
stay pair an old ring with a kernel ring of another ring set, or with an
open piece that keeps its chords under the crossing guard.

**Cost to change later.** The fit is one argument of the converter and
one line of the recipe (`kernel_pocket.rs`). The OffsetRings rule of the
comparison is one function (`built` in `move_compare.rs`).
