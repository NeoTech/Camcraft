## #9908 - Carry declared wire-insert bore credits across setups and extend through-bore floor to tap-drill break-through

**What was decided.**
1. In `crates/app/src/stock_sim_plan.rs` and `crates/app/src/stock_sim_carry_credits.rs`, store `(InsertBore, bool)` (`through`) on `Planned::insert_bores` and extend each through bore's `floor` via `reach_through_bores` to the deepest upright on-axis non-rapid drill move in the same setup whose tool radius is at most `b.major`.
2. Replace the `Mapping::Identity`-only insert credit in `credit_face` with `insert_on_face`, transforming the bore's axis endpoints through `setup_relative::transform_between`, rejecting bores rotated out of alignment with the judged frame's Z axis, and crediting the opposite face only when `through` is `true` (blind bores credit their entry face only).

**Why.**
A through wire-insert hole opens in both faces of a flipped part, and its tap drill breaks out past the thread's own run-out.
Crediting only `Mapping::Identity` convicted legal two-setup programs after a flip.
Gating opposite-face credit on `through` ensures a blind insert bore cannot mask an overcut entering from the back side of the part.

**Considered and dropped.**
- Crediting blind bores on both faces and relying solely on `p <= b.top + tol` in `credit_insert_bores`: dropped because an opposite-face pocket whose floor coincides with the blind bore's floor could mask a breakthrough gouge from the back side.
- Extending `camcraft_sim::stock_sim::InsertBore` with a `through` field: dropped to keep the change strictly within `camcraft-app` without widening `camcraft-sim`'s public struct or triggering unnecessary downstream rebuilds.

**Cost to change later.**
Low: confined to `stock_sim_plan.rs`, `stock_sim_plan_placed.rs`, and `stock_sim_carry_credits.rs`.
