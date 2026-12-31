# Decision 10265: Judge Slot Undercut against the true circle of an upright round stock

- **Date:** 2026-12-31
- **Issue:** [NeoTech/Camcraft#10265](https://github.com/NeoTech/Camcraft/issues/10265)
- **Decided by:** `m3-agy` (`mkinney`, unattended under Autonomous Work Law)

## Context

`undercut_law` (`crates/sim/src/verify/undercut.rs`) checks each disc of the
undercut head, neck, and holder against the polygon of `VerifyContext::stock`.
For an upright cylinder (`StockShape::Cylinder`), that polygon is a 32-sided
approximation inside the true circle, leaving a sliver up to `R * (1 - cos(PI/32))`
(`0.24 mm` at `D100`, `0.72 mm` at `D300`). In addition, `acquit_undercut_by_prior`
sampled only dexel cell centres via `prior_top`; a grazing overlap narrower than
one cell returned `f64::NEG_INFINITY` and falsely acquitted standing round stock
whenever any earlier cut existed in the setup.

## Options Considered

1. **Reuse `RoundStock` + `DiveProof::cut_ahead` (Chosen):**
   - Add `RoundStock::disc_meets` on the true circle and consult `RoundStock::of(cx)` in `undercut_law`.
   - Keep `acquit_undercut_by_prior` signature intact and add `acquit_undercut_with_proof` taking `Option<&VerifyContext>` and `Option<&CutAhead>`; when `RoundStock::of(cx)` is `Some` and `rd.disc_meets(c, r)` holds, acquit only if `cut_ahead` proves the disc clear down to `limit` (failing closed when `cut_ahead` is `None`).
   - Add a scoped cache salt (`stamp_10265`) for `OpParams::SlotUndercut(_)` under `StockShape::Cylinder`.
2. **Refine dexel cell resolution globally:**
   - Increases simulation memory and runtime for all operations and still leaves sub-cell quantization error.
3. **Rewrite all `acquit_undercut` stock shapes onto `DiveProof::cut_ahead`:**
   - Larger change beyond `#10265`; keeping `prior_top` for non-round shapes preserves existing sub-cell ridge behaviour cleanly.

## Decision

Take **Option 1** (`RoundStock::disc_meets` + `DiveProof::cut_ahead` + scoped `stamp_10265`).

## Consequences

- Any saved `SlotUndercut` operation on a cylindrical setup stock invalidates once and regenerates with true-circle undercut checks.
- No example catalog project or non-cylindrical operation stamp moves.
