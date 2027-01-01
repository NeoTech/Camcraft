## #10265 - Judge Slot Undercut against the true circle of an upright round stock

**Decided.** `undercut_law` and `acquit_undercut_with_proof` (`crates/sim/src/verify/undercut.rs`, wired from `crates/app/src/operation/prior_reread.rs` and `generate.rs`) now test each cutter head, neck, and holder disc against `RoundStock::disc_meets` (`crates/sim/src/verify/round_stock.rs`) when judging beside an upright cylindrical stock (`StockShape::Cylinder`). In `acquit_undercut_with_proof`, when `prior_top <= limit` and the move's limit lies below `stock_top_z` (`cx.is_none_or(|c| c.stock_top_z.is_nan() || c.stock_top_z > limit)`), any disc meeting the true circle is acquitted only if `DiveProof::cut_ahead` proves the disc clear down to `limit` (failing closed when `cut_ahead` is `None`). A scoped cache salt (`stamp_10265`, writing `undercut-round-10265`) marks cached `SlotUndercut` operations on `StockShape::Cylinder` stale once while keeping all other operations and stock shapes untouched. Decided by worker (unattended under Autonomous Work Law).

**Why.** `undercut_law` previously checked each disc only against the faceted polygon of `VerifyContext::stock`. For an upright cylinder (`StockShape::Cylinder`), that 32-sided polygon falls inside the true circle by `R * (1 - cos(PI/32))` (`0.24 mm` at `D100`, `0.72 mm` at `D300`). In addition, `acquit_undercut_by_prior` sampled only dexel cell centres via `prior_top`, so a sub-cell sliver returned `f64::NEG_INFINITY` and falsely acquitted standing round stock whenever any earlier cut existed in the setup.

**What a user sees.** A `SlotUndercut` whose head, neck, or holder enters the true-circle sliver of an upright cylindrical stock (for `SrcRef::Stock` and `SrcRef::Entity`) is now refused with `UndercutLift` or `ShankHit` and blocked from posting, even when an unrelated cut exists ahead in the setup. Entries outside the true circle or in stock proved cleared by an earlier cut continue to post cleanly.

**Considered and dropped.**

- Refining the dexel cell resolution globally: increases simulation memory and runtime for every operation while still leaving sub-cell quantization error.
- Rewriting all `acquit_undercut` stock shapes onto `DiveProof::cut_ahead`: larger change beyond `#10265`; keeping `prior_top` for non-round shapes preserves existing non-round behaviour cleanly (tracked separately as follow-up work).

**Cost to change later.** Small: isolated to `RoundStock::disc_meets`, `acquit_undercut_with_proof`, the `RoundStock::of(cx)` branch in `prior_reread::acquit_undercut`, and the standalone `stamp_10265.rs` salt module.
