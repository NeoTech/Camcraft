## #10091 - Clarify and pin `SCRAPE` and convexity assumptions in law (d7)

**What was decided.** Keep `SCRAPE = 0.2` mm unchanged in `crates/sim/src/verify/rapid_stack_lean.rs` and document/pin the #9419 review follow-ups:

1. **`SCRAPE` pinned between `0.18` and `0.23` mm:** Added `rapid_stack_flutes_tests::scrape_limit_is_pinned_between_018_and_023_mm` on a straight lift out of a cut (`0.18` mm clear, `0.23` mm named).
2. **True effective limit includes up to half a cell:** Updated the `SCRAPE` doc comment and module introduction in `rapid_stack_lean.rs` to note that half a cell of the lattice adds to `0.2` mm (0.255 mm was measured on a 1 in bull R1/8 leaning 65°, 4.1 mm deep). Tightened `bull_lift_silent_scrape_stays_within_026_mm` to sweep scrape depths `0.01..=0.60` mm in `0.01` mm steps, asserting `max_silent <= 0.26` mm, first `Warning::RapidInStock { at: 1 }` hit at `<= 0.27` mm, and that the `4.1` mm deep lift is flagged. No user-guide file currently documents `SCRAPE` (only `docs/decisions/9395-leaning-rapid-flutes.md` and this file mention it).
3. **Non-convex form outlines:** Documented in `rapid_stack_flutes.rs` that `span` and `sweep_holds` assume a convex solid of revolution; a form mill is refused earlier by `operation::tool_gate::unread_tip_refusal`, pinned across every operation door by `crates/app/tests/tool_law.rs:246` (`form_mill_is_refused_by_every_door`; no leaning-rapid `FormMill` test is added because form mills are blocked before path generation).
4. **Column-wide allowance:** Updated both the module introduction and the `leaves_cut` comment in `rapid_stack_lean.rs` to note that metal higher or lower in the same column receives the `SCRAPE` allowance too, not only the face the cut touched.

**Why.** Follow-ups from reviews `6555746249` and `6556429961` on PR #9419 (#9395); no runtime behavior change is needed.

**Considered and dropped.**
- Changing `Flutes::of` to add a new form-mill cylinder branch: dropped because `unread_tip_refusal` already refuses form mills before reaching law (d7).
- Tightening `SCRAPE` below `0.2` mm: dropped because existing swarf and flowline jobs scrape up to `0.18` mm on exit lifts.

**Cost to change later.** Low. If a future lattice refinement removes the half-cell contribution or a form mill reaches law (d7), update the test bounds and `Flutes::of` together.
