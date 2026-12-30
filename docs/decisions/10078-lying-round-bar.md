## #10078 - Lying round bar pins and documented cases from #10032 review

**What was decided.** Keep production code unchanged for #10078, add the missing tilted-plane regression pin for `cap_solids`, and record the two remaining #10032 review points:

1. **Tilted-plane `cap_solids` pin (`crates/app/src/operation/generate.rs:5551`).** Added `lying_round_feed_9921::a_tilted_plane_on_a_lying_round_bar_holds_the_band_over_the_mesh` (based on the probe in PR #10032 comment `#8207928211`). Replacing `bar_solid.as_deref()` with `None` at `generate.rs:5551` turns this test red.
2. **Why `true_top.rs:53` (`left.max(top)`) is unreachable from `camcraft-app`.** For a lying `StockShape::Cylinder`, `crates/app/src/stock_grid.rs:174` constructs the prior grid via `Dexel::laid_cylinder` (`crates/sim/src/stock_sim/laid_cylinder.rs:156`), which initializes every uncut column directly from the exact analytic circular section (`cylinder.section`, line `181`) rather than the 32-gon mesh. Carried setups (`rest::setup_sure`) start every uncut column at `entry_top >= bar.top()`. For `StockShape::FromModel`, `analytic_stock` is `false`, so `true_top::lying` returns `None`. Therefore `left.max(top)` is never needed for `camcraft-app` grids; it stays tested directly by `true_top_tests::a_column_is_raised_only_where_nothing_cut_it` as a verifier-level invariant for any caller that passes a mesh-derived grid.
3. **400 mm bar, `5.62°` turn, 5 mm neck, 11.09 mm flute, 4.896 mm deep cut ahead along the Slot line.** Reproduced in `lying_round_feed_9921::point_3_400mm_bar_side_vs_corner_after_deeper_cut_ahead`: with a corner on top (`0.0°`) there are no warnings (`[]`), while with a side on top (`5.62°`) the verifier emits one safe-side `ShankHit { at: 3, part: false, point: None, short_mm: 0.0 }`. Recorded here as a known safe-side over-hold (not a silent cut or collision).

**Why.** All three items of #10078 are test/documentation follow-ups from PR #10032 (`#9920`, `#9921`) with no unsafe shop output today.

**Considered and dropped.**
- Changing `true_top.rs:53` or removing `uncut_to_the_round`: dropped because it protects any direct `camcraft-sim` caller that passes a mesh-sampled `Dexel`.
- Relaxing the `5.62°` case without a full root-cause fix: dropped because the existing behavior is on the safe side and out of scope for a pin/decision follow-up.

**Cost to change later.** Low. When the cause of the safe-side `ShankHit` at move 3 on the `400 mm` / `5.62°` bar is fixed, flip the `assert!(side, ...)` in `point_3_400mm_bar_side_vs_corner_after_deeper_cut_ahead` to `assert!(!side, ...)`.
