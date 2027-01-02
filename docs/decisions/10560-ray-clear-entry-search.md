## #10560 - Stock field: end an entry search when the ray provably misses, save `hypot` calls

**Decided.** Two functions of the field engine do less work and return the
same bits:

1. `field_ray::vertical_entry` ends its golden section as soon as the reads
   that it has prove that the ray stays clear of the swept solid. The
   distance up the ray is convex, so between two reads and beyond them it
   lies above the line through its neighbours. When the lowest point of
   those lines is over the margin, the whole search could only answer NaN,
   and the function answers NaN at once. The read at the minimum is no
   longer made a second time.
2. `field_solid::pose_dist` calls `hypot` only where the value needs it: a
   zero leg gives the other leg, and the least of several distances is
   taken on the squares where they differ by more than rounding.

**The margin.** `clear_over` states it: 6 times the search residual plus
1e-5 of the offset from the path plus 1e-9 of the coordinates. The largest
rounding in a read is some 3e-8 of the offset (`rho` beside the axis). With
the margin at a hundredth of its value the random comparison still found no
difference.

**Where it does not apply.** A helical arc and the lathe's ring are not
convex up the ray. They keep the whole search.

**Why.** Profile of this engine on one thread: the entry search took 40 to
55 % of an adaptive pocket with a flat tool and of 3D finish moves with a
flat and a bull nose. On those finish moves about 69 % of the searches
answered NaN, each after its full 36 reads of the sweep's distance. On an
oblique move one read is itself a golden section of 34 poses.

**Measured** (release, Linux x86_64, 4 cores, before = `main` ebb10493dd, old
and new in turn): `stock_field_cost` is faster on each of its 25 programs,
1.13x to 1.66x, 14.05 s -> 11.39 s in sum, with the same work counts. The PR
has the table, the rotary cases and the `camcraft-sim` runs.

**Dropped.**
- Fewer bisection rounds, or a bound on them: an entry that is found would
  need the same proof at each round. Small gain, more to check.
- A sign-only copy of `Sweep::dist` for the search: a second copy of the
  sweep's own search to keep in step.
- Constants kept for each sweep: a changed enum, and #5263 measured 2.5 %.

**Pinned.** `field_ray_tests` keeps the whole search as a test-only
reference and compares every answer bit for bit, for each tool, on level,
ramped, plunged, tilted, arc and helical moves, down to 1e-9 mm beside the
edge between a miss and an entry. `field_solid_tests` does the same for
`pose_dist` against its plain formula.

**Cost to change later.** Local to the two functions. Taking either part
out restores the old cost and changes no result.
