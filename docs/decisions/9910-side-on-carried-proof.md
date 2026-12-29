## #9910 - Side-on carried-stock proof bounds for facing chords, touching jaws, and helical flat arcs

**What was decided.**
1. Inset each candidate chord end in `side_uniform_remove` by `CHORD_IN = 1e-9 mm` before testing the rectangle corners with `holds(w, h)`.
2. Allow `MeshQuery::resolve` in `carried_boundary_scan.rs` to split off a steel boundary whose thin side exceeds `STEP * 0.5` (`5e-7 mm`), gated by `ResolveState::thin` so at most one thin split runs between two geometric halvings.
3. Store `(floor, top)` directly on `LevelFlatArc` and add `Cut::helical_flat_bracket` for level rays (`direction[2] == 0.0`) through helical flat `ArcPiece` entries, keeping slanted rays (`direction[2] != 0.0`) on the existing subdivision. Check `inner.between(p.z)` first, then keep rays whole when `p.z` is within `HELICAL_END_MARGIN = 5e-4 mm` (`0.5 um`, `5 * RAY_EPS`) of `outer.floor` or `outer.top` (returning `None` on non-finite `p.z` so bisection refuses it by name).

**Why.**
1. Insetting chord ends by `1e-9 mm` strictly shrinks the claimed uniform removal so it never over-claims removed material, while preventing 1-ULP rounding (`6.350000000000001 > 6.35`) from dropping an entire facing pass.
2. Splitting a touching jaw face off once between halvings reads the full contact strip at once instead of subdividing down to `2e-3 mm` leaves, while `ResolveState::thin` prevents repeated micro-splits on the residual strip. Grouping `(inside, prefer_x, thin)` into `ResolveState` also keeps `resolve` under clippy's argument limit.
3. Computing `outer.top = z_hi + flank` and `inner.top = z_lo + flank` avoids `flank - rise` cancellation and guarantees `inner.between(z) => outer.between(z)` in IEEE 754 arithmetic. Guarding with `direction[2] == 0.0` preserves exact tilted-carry reads (#5435). Checking `inner` first preserves exactness on micro-pitch helices (`rise <= 5e-4 mm`). Keeping rays within `5e-4 mm` of `outer.floor` or `outer.top` whole is strictly on the safe side (leaves at most `0.5 um`, 20x under `CARRIED_CONTACT_TOL = 0.01 mm`), prevents setup-translation rounding (`(z + t) - t > z`) and near-floor rays (`<= RAY_EPS`) from exhausting `RAY_BUDGET`, and keeps every deeper ray well under `100,000` steps even for a `25.4 mm` cutter.

**Considered and dropped.**
- Widening the `dist2d_seg <= r` corner test by a positive epsilon: dropped because widening can over-claim removed material outside the tool disc.
- Lowering `GUARD` globally or allowing unlimited thin splits: dropped because a split placed `STEP` off a face could trigger repeated thin splits without shrinking the long axis.
- Applying `helical_flat_bracket` to slanted rays: dropped because a slanted ray leaves the horizontal cross-section band (`p.z` is not constant along the ray).
- Strict `outer.between(p.z)` with `0` end margin or `1e-4 mm` margin: dropped because `0` margin exhausts `RAY_BUDGET` whenever setup translation rounds `p.z` a bit above `outer.floor`, and `1e-4 mm` still exhausts `RAY_BUDGET` on cutters `>= 12.7 mm` in diameter.

**Cost to change later.**
Low. All three changes stay internal to `crates/sim/src/stock_sim/` with no public API or serialized format change.
