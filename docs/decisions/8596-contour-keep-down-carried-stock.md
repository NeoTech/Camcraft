## #8596 - Use the actual first cut level in `contour_pass_floor::cut_above`

**Decided:** In `crates/motion/src/machining2d/contour_pass_floor.rs` (`cut_above`), determine the first cut level with `levels::stock_over(p.top_z, p.links.approach.stock_top, span * 1e-9)`:
- When `stock_top` stands over `top_z` (`stock_over` is `true`), the first level from `levels::cut_levels_under` is `p.top_z`, so only `z >= p.top_z - SLACK` skips the proof.
- Otherwise (`stock_over` is `false`), the first level is `p.top_z - p.stepdown`, so `z >= p.top_z - p.stepdown - SLACK` skips the proof.

Added scoped stale salt `crates/app/src/operation/stamp_8596.rs` (scoped to `OpParams::Contour` with `links.pass == Link::KeepDown`).

**Why:** Previously `cut_above` used `p.entry_top() - z <= (p.entry_top() - p.top_z).max(0.0) + p.stepdown + SLACK`, which summed carried stock and stepdown. When `stock_top > top_z` made `top_z` the first level, the second level (`top_z - stepdown`) also bypassed the proof and fed through uncut stock of depth `carried + stepdown`. Checking `stock_over` matches `cut_levels_under` exactly and preserves the #8368 test where `material_top` is set without `stock_top` (so the first level really is `top_z - stepdown`).

**Dropped:**
- `p.entry_top() - z <= (p.entry_top() - p.top_z).max(p.stepdown) + SLACK`: breaks `#8368`'s `cut_above_reads_the_first_level_under_carried_stock` pin when `material_top` is set with `stock_top == None`.

**Cost / Change later:** Minimal (`cut_above` + scoped salt `stamp_8596.rs`).
