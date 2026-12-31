## #10261 - A leaning zero-length rapid is judged at its pose

**Decided.** Law (d7) in `camcraft-sim` (`withdraws` in `rapid_stack_lean.rs`) now requires a non-zero lift along the tool axis (`h > LIFT_TOL`) before it skips checking the tool against standing stock. A zero-length leaning rapid (`m.from == m.to`, unchanged pose) is no longer treated as a withdrawal, so law (d7) checks the tilted cutter against uncut stock even when `from.z >= clearance` and `verify::posted_start` leaves move 0 alone.

**Why.** When a Multi-Axis Contour opens with a leaning pose at or above the clearance height (with Retract off, or with Retract at the clearance height), move 0 has zero length. Its displacement was `[0, 0, 0]`, giving `h = 0.0`, and `h >= 0.0` returned `Some((axis, 0.0))` as if the tool had moved out along its axis. Law (d7) then skipped checking the cutter at that pose, even when the side of a leaning ball dipped into the stock top.

**Choices.**

1. **Require non-zero lift (`h > LIFT_TOL`) in `withdraws`.** Both zero-length opening moves (`i == 0`) and zero-length moves after a traverse are checked at their leaning pose; actual withdrawals along the axis (`h > LIFT_TOL`) are still exempt. *Dropped:* changing `verify::posted_start` to clone starts when `from.z >= clearance` (that leaves zero-length moves at clearance unchanged, and does not cover later moves). *Dropped:* salting all leaning operations, which would mark unrelated five-axis `.camproj` baselines stale.
2. **Split the raw-path assertion in `#10187`'s zero-length unit test (`posted_start_tests.rs`).** For `UP`, a zero-length move inside stock still yields no finding on the raw path until `posted_start` adds the plunge from clearance. For `LEANS`, a zero-length move inside stock now names `RapidInStock { at: 0 }` on both the raw path and the posted path.
3. **Scoped salt `leaning-zero-length-rapid-10261` on `OpParams::MultiAxisContour`.** A cached Multi-Axis Contour that stood at clearance with a dipping ball now reads Stale once and re-verifies. Other operation kinds keep their stamp.

**Cost to change later.** Low: one comparison (`h > LIFT_TOL`) in `rapid_stack_lean.rs`, one stamp module `stamp_10261.rs`.
