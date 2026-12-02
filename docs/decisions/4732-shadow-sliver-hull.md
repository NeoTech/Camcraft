## #4732 - A facet shadow is built as a convex loop on the grid

**What was decided.** `slice::shadow_above` hands each clipped facet to
the new `Loop::convex_hull` (`crates/geometry/src/geo2d/hull.rs`) before
`Region::union_all`. The hull snaps the points to the 1 nm region grid
first, and then builds the loop from those grid points in exact integer
arithmetic (Andrew's monotone chain). A set of points that falls on one
grid line or one grid point gives no loop.

**Why.** A clipped triangle is convex, so its shadow cannot cross itself.
The refusal "loop crosses itself" came from the snap to the grid: the ring
of a shadow narrower than the grid became a bow-tie there, and one such
facet refused the section of the whole model (94 of 1999 heights on the
issue's block). The hull is made from the same grid points that the
boolean engine reads, so the loop it gets is always simple. The hull of a
convex ring is that ring, so each other shadow keeps its area. The hull
never has less area than the ring on the grid: no part material is lost
from a keep-out region (Prime Directive).

**Dropped.**
- An area floor that removes small facet shadows. It needs a tuned
  number, and it removes material from a keep-out region by a threshold.
  It also does not remove the cause: a sliver above the floor can still
  cross itself on the grid.
- An even-odd reading of the facet loop (as `Region::from_slices`). The
  pieces of a bow-tie have opposite windings, and `union_all` reads each
  loop as material that must be counterclockwise.
- A change of the refusal in `Region::union_all`. Its other callers pass
  loops that are not known to be convex, and the refusal is correct for
  them.

**Recorded paths that moved.** The old ring had a second fault that gave
no refusal: a sliver ring that was counterclockwise in millimetres could
be clockwise on the grid. `union_all` then read it as negative material.
On `fig8.step`, 50 to 66 facet shadows at each level did this. The new
keep-out region contains the old one, is about 1e-5 mm^2 larger (of
6847 mm^2), and has fewer vertices. The fig8 paths that follow that
boundary keep their levels and their cut length (within 0.003 mm) and move
by 0.011 mm at most, where the arc fit reads the cleaner boundary. Four
goldens that agree with `main` were recorded again:
`kernel_pocket2d_fig8_waterline_auto.cl`, `offset2d_fig8_auto.cl`,
`offset2d_fig8_outside.cl`, `offset2d_fig8_outside_arc.cl`. Six other fig8
goldens are stale on `main` without this change (#4610, #4574). They were
not recorded again here: those issues own that check.

**The wedge fixture is beside its test.** A STEP file in
`testdata/models` needs a pinned row in the kernel's `step_agreement`
bench, and that row holds a recorded reading of a reader that is no
longer in the workspace. The block pins only the section sweep, so it is
in `crates/geometry/tests/slice_shadow_sliver/`.

**Limits.** A shadow that is narrower than 1 nm everywhere adds no loop.
It has no area on the grid, and the grid is the resolution of each region.
A facet with a coordinate that is not finite or is out of range is skipped
as before; the section (`material_above`) refuses such a model.

**Cost to change later.** One call in `shadow_above`. `Loop::convex_hull`
is a public function of `camcraft_geometry::geo2d`; the doc of
`Region::union_all` already named it.
