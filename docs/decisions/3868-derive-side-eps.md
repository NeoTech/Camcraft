## #3868 - Derive level_rings::SIDE_EPS from geo2d::ARC_TOL

**Decided.** Export `ARC_TOL` (in mm, `ARC_TOL_UNITS / SCALE`) from
`camcraft_geometry::geo2d`, and set `level_rings::SIDE_EPS` to
`4.0 * ARC_TOL` (0.020 mm at the 0.005 mm arc tolerance).

**Why.** `level_rings::sides` splits the cutter-centre boundary into ring 0
and walls against the buffered start side. The cutter-centre area and the
start side flatten round joins apart by up to `ARC_TOL` each (`2 * ARC_TOL`
together). Buffering the start side by `SIDE_EPS` also uses round joins
that flatten by up to `ARC_TOL` at sharp corners. A factor of 2 leaves no
margin at sharp corners when the boundary stands `2 * ARC_TOL` past the
corner tip. A factor of 4 keeps one full `ARC_TOL` margin at sharp corners
and stays well below the 0.1 mm real-wall pin.

**Dropped.**
- A factor of 2 (`2.0 * ARC_TOL`): leaves no margin at sharp corners where
  the start-side buffer flattens its own round join.
- A factor of 3 (`3.0 * ARC_TOL`): leaves zero margin against a `2 * ARC_TOL`
  mismatch plus `ARC_TOL` corner-join flattening.
- A fixed `1e-2` constant: breaks again when `geo2d::ARC_TOL_UNITS` moves.

**Cost to change.** Small: one constant in `crates/geometry/src/geo2d.rs`,
one multiplier in `crates/motion/src/machining2d/level_rings.rs`, and the
two `#3750` `pocket_band` goldens (`pocket_band_inside.cl`,
`pocket_band_outside.cl`) updated for the 10 um boundary shift.
Pinned by `the_side_tolerance_keeps_a_real_short_wall_and_drops_a_flat_sliver`
and `the_side_tolerance_covers_a_sharp_corner_without_splitting_into_walls`
in `crates/motion/src/machining2d/ring_side_tests.rs`. The 10 to 19 um CL
coordinate shifts in `pocket_band_inside.cl` and `pocket_band_outside.cl`
(for example, outside arc X moves from `15849` to `15830`, 19 um) carry a
breaking release classification under **The class follows the diff**.
