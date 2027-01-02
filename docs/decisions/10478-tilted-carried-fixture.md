## #10478 - Carried fixtures after a tilted cut in an earlier setup

**Recommended default, taken unattended** (AGENTS.md "Autonomous Work
Law"). The maintainer can overturn each point below.

- **Return `None` from `Stock::of` only where `rest::carry_refusal` also refuses.**
  Previously `fixture_carried::stock::Stock::of` turned every error from
  `rest::entered_body` into `None`, assuming every operation in the setup
  refused generation. When an earlier setup contained a tilted cut (which
  the column engine refuses), `Drill` and `Face` still generated, so
  `verification_gate` returned empty and a fixture standing inside the
  carried stock posted silently. `Stock::of` now returns `None` only when
  `rest::carry_refusal` is `Some`, and otherwise preserves the error in
  `unread` so every fixture that is not proven clear is held by name with
  `FIXTURE_HOLD_NOT_JUDGED`.
- **Use `rest::entered_upright_body` as a conservative superset to clear
  fixtures provably outside the stock.** Cutting operations only remove
  material, so the carried body with tilted cuts omitted always contains
  the real carried stock.
  - If `entered_upright_body` succeeds and `fixture_judge` proves the
    fixture clear (without exhausting the work budget, and still checking
    `self.real()` behind a clip), the fixture passes.
  - If the fixture touches or enters the upright superset, or if
    `entered_upright_body` is unavailable (`None` or `Err`), the post is
    held honestly with `FIXTURE_HOLD_NOT_JUDGED` and the underlying
    `entered_body` reason rather than claiming a penetration depth that a
    tilted cut might have removed.
- **Name an actionable way out.** The hold line advises giving the setup
  its own stock and keeping the fixture clear of it, which removes the
  unreadable carry boundary and resolves any own-stock clash.

**Considered and dropped.**

- **Hold every fixture unconditionally when `entered_body` fails.**
  Simpler, but blocks fixtures that stand clearly outside the uncut block
  (such as 10 mm away) even though tilted cuts can only remove material.
- **Report `FIXTURE_IN_CARRIED` with the depth into the upright body.**
  Dishonest when the omitted tilted cut may have machined away part or
  all of that region; `FIXTURE_HOLD_NOT_JUDGED` states the actual reason.
- **Also add an uncut-block fallback inside this PR.** Left out to avoid
  duplicating open PR #10432's `OBLIQUE_STOCK` handling; the `unread`
  slot in `Stock` cleanly accommodates it if needed later.

**Cost to change.**

- Small: isolated to `crates/app/src/fixture_carried/stock.rs` and the
  pinning tests in `crates/app/tests/carried_vise_seat/tilted_cut.rs`.
