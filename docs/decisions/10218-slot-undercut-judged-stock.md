## #10218 - Pass the raw stock to Slot Undercut verification and add a scoped cache salt

**Decided.** `material_source::judged_stock` (`crates/app/src/operation/material_source.rs`) now returns `Some(&material.facets[..])` for `OpParams::SlotUndercut(_)` on `SrcRef::Stock`, matching `Bore` and `Thread`. A scoped staleness salt `stamp_10218` (`crates/app/src/operation/stamp_10218.rs`, writing `slot-undercut-stock-10218`) marks cached `SlotUndercut` paths with `SrcRef::Stock` stale once while keeping every other operation and `SrcRef::Entity` stamp unchanged.

**Why.** `slot_undercut_op::footprint` computes the authored slot band `a..b` as `region`, omitting the entry station `a - tangent * run_in`. With `VerifyContext::stock == None`, `undercut_law` (`crates/sim/src/verify/undercut.rs`) and `rapids_in_stock` (`crates/sim/src/verify/rapids.rs`) both fell back to `cx.region`, so a rapid or plunge down at the entry station into uncut stock outside `a..b` missed both laws and posted without findings. Supplying the stock mesh lets both laws test the full cutter disc against the actual uncut stock and prior cuts, while keeping clearance when the entry station stands past the stock edge or in prior-cleared stock.

**What a user sees.** A Slot Undercut in the stock whose run-in leaves the head over the block at the entry or at the exit is now held, and the refusal names each Z move. A longer run-in, or a pocket cut before at that station, releases it. The two are pinned as jobs that still post.

**Considered and dropped.**

- Widening `slot_undercut_op::footprint` to include the entry station or the stock perimeter: `region` defines the machined slot walls for path generation and gouge checking; widening it would conflate entry air clearance with the cut boundary.
- Validating `retract_z >= stock_top` in `UndercutParams::validate`: parameter validation does not read stock geometry or prior operations' cuts, so it would reject valid programs whose entry station stands outside the stock (`run_in` clear) or in a previously cleared entry pocket.
- Bumping `GENERATOR_OUTPUT_VERSION`: marks all cached toolpaths stale across every operation type; the scoped `stamp_10218` salt limits invalidation to `SlotUndercut` with `SrcRef::Stock`.

**Cost to change later.** Trivial: a single match arm in `judged_stock` and the standalone scoped salt module `stamp_10218.rs`.
