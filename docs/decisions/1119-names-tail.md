## #1119 - the last unnamed inputs outside the files of open PRs

**Decided.** These inputs take an accessible name:
- each boundary role combo: "Boundary N role" (the row shows only "N.");
- the Clearance field of the Do not touch row: its "Clearance" label
  (`named_by`);
- the rename text field of the operation page: its "Name" line
  (`labelled_by`);
- the Profile X, Profile Y and Profile angle fields of a DXF profile on
  the Stock page: the grid label of each row (`named_by`).

The frame tests of `boundary.rs` move to `boundary_frame_tests.rs`
(`#[path]`), so that `boundary.rs` goes below 400 lines.

**Why.** egui_kittest 0.37 fails a test on each unnamed widget (#658).
`boundary.rs` is no longer in an open PR after #4524 merged.

**Dropped.**
- The text box of the shortcut test scaffold in `tests.rs`
  (`file_keys_queue_their_commands`): it is test code, not app UI, and
  six open PRs change `tests.rs`. The egui 0.37 PR names it.
- `layout::grid_row` of PR #4617 for the DXF profile rows: `named_by`
  gives the same names with a smaller diff.
- The names that the merge `6555470d6` into #4617 dropped ("Material",
  "Simulation time", "Playback speed") and the build fix of #5018: PR
  #5020 restores them. This PR does not repeat that work.

**Cost to change.** Low: names only, nothing visible.
