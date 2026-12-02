## #4243 - Wire Contour compensation mode on the wire page

**Decided.** The wire page shows a "Compensation" combo (In computer,
In control, Wear) on the Geometry tab, directly under "Side". The choice
edits the page draft. Apply sends it through `EditOperationParams`, so
undo restores the previous mode. Under the combo, the page shows the text
of `operation::wire_comp::refusal` when the draft holds a setting that the
control's offset cannot use. That is the same function that the command
door calls, so the page and the door always say the same words.

**Why.** The mode is a property of the cut path, as the side is. The
side decides if the cut is an open run, and an open run is the first
refusal. So the two rows stand together. A second copy of the refusal
rules in the UI would drift from the door; one function cannot.

**Layout test.** The page law wants a `layout_page_<page>` test. The
test `layout_page_wire` is in `wire_page_tests.rs`, not in
`tests/page_layout.rs`. That file is already 437 lines, and four open PRs
change it (#4238, #4654, #4845, #5016). The wire harness (machine, wire
tool, conditions) is also in `wire_page_tests.rs`.

**Dropped.**
- A combo on the Passes tab next to the condition: the refusal is about
  geometry settings, not passes.
- Disabling the Control and Wear choices when a refusal applies: the user
  could not see why. The refusal text names the setting to change.

**Cost to change.** Small: one function in `wire_page.rs` and three tests.
