## #5587 - the Finish3D land lid is smooth with the surrounding surface

**What was decided.** The land lid over a closed opening became a smooth
rim-interpolated height field: an interpolating thin-plate spline
(`U(r) = r²·ln r`, Duchon 1977 / Bookstein 1989) fitted on the rim's
sampled surface heights, stamped one height per footprint vertex and
emitted as a two-triangle mesh per lid cell. The old per-component
plateau (one flat plane per opening, #1412/#1286) stays as the
fallback, chosen per opening when its rim cannot carry the fit.

**Why.** The maintainer (2026-12-04, his words in the issue): "it
applies a flat lid to the holes. it would be better if it was a lid
that was smooth with the surrounding surface". A flat lid planes off
the roof's own descent; the smooth lid continues it, and the parallel
raster follows the surrounding curvature over the gap. The steps the
plateau removed are still gone: one height per vertex is C0 across
every shared mesh edge, so no step edge costs the ball its seat.

**The fit, and why it is safe.**
- The rim is sampled just outside the footprint (the opening's cells
  plus the one-cell ring), walking out past the closing's shoulder and
  past cells with no facet - three cells at most - so every anchor
  stands on real surface, never on the hole's own lip or on a raised
  level of the closing.
- The fit is interpolating and is asserted: it must re-read every
  sampled rim height to 1e-6 mm before use (C0 at the rim). A fit that
  misses keeps the flat lid.
- Every lid height is clamped never below the rim's lowest sampled
  height (the issue's hard refusal-class constraint: a lid below the
  rim gouges the part at the edge). The swept-ball guard and the
  real-model verdict stay the backstop; the mutation pin shows the
  conviction firing for a lid pulled below the rim.
- Every lid height is clamped never ABOVE the component's highest
  sampled height either (#5694 review, SHOULD-FIX at `lid.rs`): the
  interpolating fit can overshoot the rim between anchors, and a lid
  above the rim sends the ball through air above the part, leaving the
  rim's high side uncut. The clamp rule is the GLOBAL BAND: every lid
  height is clamped to `[max(lo), max(all sampled anchor heights)]` -
  the below-clamp unchanged, the above-clamp at the component's
  highest rim sample. No distance rule and no jump: the clamp is
  smooth with the roof everywhere.
  **The design call, owned.** The first cut of this clamp (this fork's
  own call, before the review) took the upper envelope LOCAL: near the
  rim, the max of the two nearest anchors; in the interior, the
  component maximum. That was the wrong rule. It tried to prevent
  overshoot above the LOCAL surface, but the constraint the counted
  review actually states is only "the lid never rises above the rim's
  HIGHEST sample". On a sloped roof the local envelope pinned interior
  vertices up to 1.5 cells inside the low edge to the low anchor's
  level - about 0.11 mm below the tilted-roof plane - and jumped back
  to the fit past two cells: a flat shelf and a kink where the issue
  asked for a lid smooth with the surface. The reviewer's SHOULD-FIX
  replaced it with the band clamp.
  **Why the band is the reviewed constraint.** Between two mid-height
  anchors the fit may pass above the LOCAL rim line: over the
  opening's interior a lid above a local low line is inside the
  opening's air, not above the part. What leaves uncut material is
  air-ride above the part's rim MAXIMUM - so that maximum is the one
  hard bound on the high side. Pins: the descending-roof fixture
  asserts every lid vertex at or under the rim's sampled envelope (the
  component's highest sample); the tilted-roof fixture (rim span
  1.9 mm, just under the 2 mm `LID_SPAN_TOL`) keeps the smooth lid,
  stays inside the band both ends, departs the roof plane by at most
  0.05 mm, and pins the no-sag case at 1.5 and 2.5 cells inside the
  low edge (the reviewer's failing case, now exact: the fit shows);
  and a checkerboard-rim fixture pins that along the
  boundary-parallel line between two anchors of different heights no
  lid sample passes the higher anchor's height - with the band clamp
  that holds by the component maximum, and the pin still passes.
- The flat fallback, stated in code: a rim whose sampled heights span
  past `LID_SPAN_TOL` (2.0 mm - a landform, not a hole's lip, where the
  fit's overshoot is not held by the sampling), a rim wider than the
  solve takes (`LID_SAMPLES_CAP`, 512 samples), a rim too sparse to
  fit, or a fit that misses the rim. The note names the fallback.

**What was considered and dropped.**
- A Coons patch / harmonic (membrane) interpolation on the grid: C0 at
  the rim but no exact interpolation of the samples and no published
  interpolation identity to pin; the TPS reproduces affine data
  exactly, which the descending-roof pin rides.
- A least-squares quadratic fit: cheaper, but its rim residuals are
  not bounded tightly enough to assert C0 at the samples.
- Per-vertex floors from adjacent rim samples (stronger than the global
  rim minimum): it forced boundary vertices above the local surface on
  sloped rims; the global clamp plus the interpolating fit hold the
  boundary with less distortion.
- Waiting for #2467's `lid_of`/shared-closed-state structure: it is not
  merged, so this PR re-derives the per-component walk locally
  (component + ring8, one lid per enclosed component), exactly as the
  Haiku worker's split anticipated.

**Digests** (FNV-1a over the moves at a 1e-6 lattice, parallel raster
over the descending-roof fixture, debug build on this machine):
flat lid before `(6670, 16804836705828946329)`; smooth lid under the
band clamp `(6674, 227359882451805227)` (with the dropped near-rim
clamp: `(6676, 11746197846928985708)`; before any upper clamp:
`(6676, 5874207710277679489)`); over the tilted-roof fixture
`(8828, 1963775799516930004)` (near-rim clamp: `(9064,
7094840157310018111)`). No golden `.cl` covers a lidded fixture
(the `finish3d_*_plateau` goldens have no openings), so no golden moved.

**Cost to change later.** The fit is one module (`lid.rs`) behind
`fill_openings`'s per-component walk; a better basis (true Coons patch,
a parametric option) replaces `stamp_smooth` and nothing else. The
flat lid remains available as the fallback; making the choice a user
parameter is the maintainer's call at review.
