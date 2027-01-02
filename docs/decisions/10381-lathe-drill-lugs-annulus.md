## #10381 - Lathe axial drill first traverse against narrow lugs and teeth

**What was decided:**
- Compute `Revolved::inner` in `crates/app/src/operation/turning_outline.rs` as the minimum of the four-ray parity/hit check and the minimum radial distance from the spindle axis to every facet crossing `s ± NUDGE` (`slice_min_radius`).
- In `Cuts::stands` (`crates/app/src/operation/first_traverse_turning_stock.rs`) and `turning_holder_scene::material` (`crates/app/src/operation/turning_holder_scene.rs`), treat a non-finite inner radius (`f64::INFINITY` or `f64::NAN`) when `outer > 0` as `0.0` (solid to the axis, following `"unknown is stock"`).

**Why:**
- Narrow lugs or teeth (such as ±17° lugs or four ±20° teeth) can lie completely between the four fixed `ANGLES` rays, causing `Revolved::inner` to return `f64::INFINITY` even when `skin(s) > 0`. In `Cuts::stands` (`hole < skin`), that read the station as air and let `G00 X0. Z<R>` post through raw stock; in `turning_holder_scene::material`, `lo = f64::INFINITY` dropped the material interval.
- Even when one ray hits an outer lug, a closer lug or tooth between rays would leave `inner` too wide if only the four rays were checked; taking the minimum radial distance across all triangles intersecting the station slice plane closes that gap for all angles without losing odd-parity solid cores.

**What was considered and dropped:**
- Casting more rays (`ANGLES`): any finite set of rays can still miss a narrow lug or a closer feature between rays.
- Replacing `inner` with `0.0` whenever `hole == f64::INFINITY` without `slice_min_radius`: that would over-credit turning passes or pilots that only cut near the axis, and would still read `hole` too wide when a ray hits a farther tooth while missing a closer one.

**Cost to change later:**
- Local to three private helpers in `crates/app/src/operation/` (`turning_outline.rs`, `first_traverse_turning_stock.rs`, `turning_holder_scene.rs`); reversible in one small edit.
