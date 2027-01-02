## #10337 - Exact raw-stock sweep for a leaning first rapid

**Decided.** When `leaning_stack_hits_under` judges move 0 of a path with no program ahead (`stock.prior` is `None`), a closed raw-stock shell (`stock.solid`), a straight constant-pose leaning rapid that is not withdrawing up its own axis, and finite inputs, it sweeps the judged cutter atoms directly against `SolidIndex` instead of sampling the raw stock on 0.2 to 0.5 mm lattice cells.

**Why.** On PR #10253 (#10187), `leave_to_the_leaning_law` dropped the column law's `RapidInStock { at: 0 }` warning so law (d7) would have the only word on a leaning first rapid. Because law (d7)'s lattice has 0.2 to 0.5 mm cells, a thin sliver beside a vertical stock edge (0.02 to 0.12 mm for a 6 mm ball; up to ~0.25 mm for a larger tool) passed between sample points and posted with no finding. Sweeping the exact cutter atoms against the closed stock mesh eliminates cell quantization error for both misses and cell-bleed false holds on move 0.

**Choices.**

1. **Exact sweep on `SolidIndex` (`rapid_stack_lean_exact.rs`).** Reuses the existing `SolidIndex::hits_lo` and `Cutter::atoms()` with `tip = 0.0`, `grow = model_excess.max(0.0)`, `steel_allow = gouge_tol.max(0.0)`, and `edge_allow = steel_allow.min(0.5 * tool.radius)`, matching law (d7)'s allowance convention. *Dropped:* keeping the column law's finding when the overlap is under half a cell, because the column law is an upright disc that still falsely holds leaning tools in air channels.
2. **Part-overhang guard (`may_have_overhang`).** If `SolidIndex` reports a miss, the rapid is immediately proved clear. If it reports a hit while `cx.model` has any facet overlapping the swept band's XY box at or above its overhang plane, the helper returns `None` so the caller falls back to the lattice check (which evaluates `part_over`).
3. **Conservative `cx.cutter = None` stays flat.** When a caller omits `cx.cutter`, `Cutter::judged` returns `Cutter::flat`. In review comment 5106853978 (PR #10253), the quoted cave-edge case (ball radius 3.508, axis `(0.2759, 0.9003, 0.3366)`, end `(15.590, 5.123, 40.074)`, clearance `45.218`, roof ending at `Y = 5.099`, `Z = 38.140`) is clear by `0.943 mm` with `cutter: Some(ball)` and genuinely penetrated by the flat cylinder's bottom corner when `cutter: None`. `generate.rs` always passes `Some(cutter)`. We do not infer a ball nose from `ToolGeom::nose_radius` when `cx.cutter` is `None`.
4. **Guide text (`troubleshooting.md`).** Clarifies that a leaning tool goes lower than its tip, so its retract height needs more clearance above the stock top than its tip alone.

**Known limits.**

- When a program ahead is present (`stock.prior.is_some()`), the Dexel grid's cell resolution still bounds the check.
- A move that turns its pose along move 0, an arc, a withdrawal up its own axis, a move longer than 2000 mm (preserving the existing `Reading::Unread` fail-closed path), or a hit under a possible part overhang still uses the lattice check.
- A later leaning rapid (`at > 0`) still uses the lattice check because earlier moves in the same path can cut stock away.
- The 5,165-job random sweep from PR #10253 review 6571343679 was not re-run in this session.
