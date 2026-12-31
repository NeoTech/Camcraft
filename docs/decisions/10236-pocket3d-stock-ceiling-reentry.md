## #10236 - Read setup `stock_top` for 3D Pocket pass restarts and plunges without shifting `Approach::material_top`

**Decided.** Keep `Approach::material_top` and `top_stock::dives_into` (`crates/app/src/operation/top_stock.rs`) rapid-only. Add `Pocket3DParams::stock_ceiling()` (`material_top().max(stock_top)` when finite) and `descent::solid_top()` inside `crates/motion/src/machining3d/`:

- Read `solid_top` / `stock_ceiling` for solid-intersection checks and plunge-law guards (`reentry::reenter`, `descent::feed_down`'s `plunge_law::guard`, `descent::descend`'s sweep-capped `Arc` check, `level_ctx`'s `hop_over_leg` and `plunge_from_top`, `ladder`'s microlift landing, and `hsm`'s non-wrap landing) plus `troch::Run`.
- Keep rapid traverse and plunge-height clearance (`mat_top` / `material_top()`) unchanged.
- Clear `links.approach.stock_top = None` in `developed_entry::level_params` when `seam.is_some()` (and guard `hsm::plan_level`'s landing with `if seam.is_some() { p.material_top() } else { p.stock_ceiling() }`), because `RotaryOffset` converts `top_z` into radial `rho` coordinates while `links.approach.stock_top` remains in world Z.
- Add scoped salt `stamp_10236` (`pocket3d-stock-ceiling-reentry-10236`) for `Pocket3D` and `MultiAxisRough` caches when setup `stock_top` stands strictly above resolved `top_z` (`stock_top > top_z + 1e-6`), leaving `top_z >= stock_top` caches unchanged.

**Why.** When setup stock stands above a 3D Pocket's `top_z` by no more than `plunge_height` (for example `stock_top = 7.7`, `top_z = 6.0`, `plunge_height = 2.0`), every vertical rapid stops at `>= top_z + plunge_height = 8.0 > 7.7`. Because `top_stock::dives_into` checks only `MoveKind::Rapid`, `Approach::material_top` stayed `None` and `Pocket3DParams::material_top()` returned `top_z` (`6.0`). On the first cut level (`prev_cut == None`), `reentry::reenter`, `plunge_law::guard`, crossing hops, and HSM microlift landings treated `Z = 6.0` as the solid surface and plunged straight down 1.7 mm into `Z = 7.7` uncut stock with no note.

**Dropped.**

- Changing `top_stock::dives_into` to scan `MoveKind::Plunge` or `Feed` moves: four existing tests in `crates/app/tests/operations/` (`contour_carried_arc`, `contour_arc_thin_dive`, `contour_carried_bore`) assert that `material_top` is not carried when only non-rapid moves descend below `stock_top` (`#9038`, `#9115`).
- Raising `material_top()` globally in `descent::mat_top`: `mat_top` also sets rapid start heights (`hz = top + plunge_height`), so changing it would shift rapid and ramp elevations where no rapid dive occurred.

**Cost to change later.** Small. `stock_ceiling()` and `solid_top()` are localized to `crates/motion/src/machining3d/`, and `stamp_10236` is isolated behind one check in `crates/app/src/operation/stamp_10236.rs`.
