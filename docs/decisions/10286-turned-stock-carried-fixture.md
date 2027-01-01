## #10286 - Fixtures carried into a setup over a stock turned off the axes

**Recommended default, taken unattended** (AGENTS.md "Autonomous Work
Law"). The maintainer can overturn each point below.

- **Preserve the carry error instead of skipping the setup.** In
  `fixture_carried::stock::Stock::of`, `crate::rest::entered_body(...).ok()?`
  turned any carry error into `None`, so `carried_fixture_verdicts_with`
  skipped the setup assuming every operation would fail generation.
  An operation that does not refuse generation on `OBLIQUE_STOCK` (such
  as `Drill` or `Face`) then posted with a fixture standing inside the
  turned carried stock. `Stock::of` now preserves `OBLIQUE_STOCK` in
  `chain_err` and feeds it through `Stock::read`, while leaving other
  carry refusals to the setup's own operations.
- **Judge `OBLIQUE_STOCK` against the origin setup's uncut block.**
  Because stock simulation does not run on a block turned off the
  machine axes, cuts from earlier setups cannot be simulated, but cutting
  operations only remove material. For `OBLIQUE_STOCK`, `Stock::read`
  transforms the carry origin's uncut stock facets (`world_facets` via
  `setup_relative::transform_between`) into the current setup and tests
  the fixture solid with `fixture_clash::meet` (covering closed overlap,
  open meshes, and missing geometry conservatively).
  - **Overlap / unreadable:** holds by name with
    `FIXTURE_HOLD_NOT_JUDGED`, names `OBLIQUE_STOCK`, and gives a working
    way out: set the stock of the carry origin square to the axes
    (turning the part if needed) and keep the fixture clear.
  - **Provably outside the uncut block** (such as 10 mm clear): returns
    clear for that fixture instead of a false hold.
- **Keep `give '<setup>' its own stock` only for non-`OBLIQUE_STOCK`
  errors.** For `OBLIQUE_STOCK`, advising an own stock fails when the
  setup stays in the same hold or keeps the turned block. Naming the
  carry origin setup's square stock + clear fixture fixes the carry
  chain directly and lets `stock_sim` judge as well.

**Considered and dropped.**

- **Hold every fixture unconditionally when `entered_body` returns
  `OBLIQUE_STOCK`.** Simpler, but unnecessarily blocks setups whose
  clamps clearly stand outside the turned raw stock.
- **Judge `"stands inside"` against the uncut block directly.** Could
  claim an overlap in stock that an earlier setup already faced off,
  when cuts were not simulated; `FIXTURE_HOLD_NOT_JUDGED` states the real
  reason honestly.

**Limits.**

- An uncut-block overlap holds the fixture even if an earlier setup cut
  that region away, until the carried stock is set square to the axes so
  the simulation can prove the clearance.
- Touching within `fixture_clash::PENETRATION_MM` (0.05 mm) on an uncut
  turned block is treated as contact rather than collision, matching
  `fixture_in_work`.

**Cost to change.**

- Small: isolated to `crates/app/src/fixture_carried/stock.rs` and one
  call site in `crates/app/src/fixture_carried/gate.rs`.
