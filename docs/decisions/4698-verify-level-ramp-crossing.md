## #4698 - Crossing law reports level chords strictly inside a ramp's Z span

**Decided.** Both `verify::crossing::crosses` (`crates/sim/src/verify/crossing.rs`) and `machining2d::arc_cross::z_depths_overlap` (`crates/motion/src/machining2d/arc_cross.rs`) share `verify::crossing_z_overlap`:
- Two planar chords cross only at one Z plane (`za0 == zb0`).
- A planar chord and a ramp or helix chord overlap when the planar Z lies strictly between the ramp's end depths (`lo < z && z < hi`). Touching only at the ramp's start or end depth stays exempt as a graze.
- Two non-planar chords overlap when their open Z bands overlap (`alo.max(blo) < ahi.min(bhi)`), keeping endpoint grazes exempt.

**Why.** The prior formula (`min(maxes) - max(mins) > 0.0`) returned `false` for every level-versus-ramp pair because a planar chord has zero Z width. Updating `verify::crossing` alone caused `camcraft-motion` entry planners to emit crossings against prior levels:
- `machining2d::entry_restart` (`pass_link` on round Zigzag + Ramp pockets) emitted a straight `Descent::Ramp` across prior level rows because `arc_cross::z_depths_overlap` still had the old predicate. Sharing `crossing_z_overlap` makes `entry_restart` detect the crossing and fall back to the boundary-ring zig ramp (`ramp_fallback`).
- `machining3d::descent::probe_helix` rotated two level-entry helices in `crates/motion/tests/golden/kernel_pocket3d_waterline_helix_levels.cl` to crossing-free centers clear of earlier waterline rings.
- `machining3d::descent` (`Ramp`, `Arc`, and `zig_fallback` in `fallback`) previously lacked `moves_cross_prior` checks (`push_if_clear`), allowing Level 2+ descents starting at `mat_top + plunge_height` to cross earlier level cuts on `slab`/`boss`/`blind_floor`/`pocket3d_troch`; guarding them with `push_if_clear` falls back cleanly to `substituted_dive` when a ramp or arc crosses prior cuts.

**Considered and dropped.**
- Keeping `arc_cross::z_depths_overlap` unchanged and fixing `verify::crossing` alone: default `PocketStrategy::Zigzag` with `Entry3D::Ramp` on round pockets would emit post-blocking `Warning::Crossing` warnings and fail `entry_links::entry_approach`.
- Duplicating the new Z-overlap logic in `arc_cross.rs`: `camcraft-motion` already depends on `camcraft-sim`, so sharing `crossing_z_overlap` prevents future predicate drift.

**Cost to change.** Reversing the fallback behavior on `Zigzag` + `Ramp` restarts would require changing `pass_link`'s restart start height (`mat_top` instead of `mat_top + plunge_height`) or adjusting `entry_restart`'s cross check; one local edit in `crates/motion`.
