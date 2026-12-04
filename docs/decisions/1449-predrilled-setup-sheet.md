## #1449 - The setup sheet names the holes of a pre-drilled entry

**What was decided.** Under the row of an operation whose
`links.approach.predrilled` is on, the setup sheet prints one of three
blocks:

- The toolpath is current and goes down one or more drilled holes: the
  line `PRE-DRILLED ENTRY: drill these holes before this operation runs -
  the tool plunges down them`, then one `entry` line for each position,
  with X, Y, the lowest Z of the plunge there, the diameter of the drill
  and the name and tool of the drilling operation.
- The toolpath is current and goes down no drilled hole: one line that
  says so, and that the entry of the operation stands.
- The toolpath is not current: the instruction to drill the entry holes
  first, and a `!` line that says the positions are not known.

An operation without the flag prints nothing.

**Why.** The issue wants the pre-drilled entry in the setup sheet: the
plunge is a move into what the program believes is air, so the operator
must know which holes to drill, and where. The sheet is the operator's
document.

**How the positions are found.** The sheet reads two cached toolpaths
and prints where they agree. An entry is a straight feed descent of the
operation at the XY (within 0.001 mm) of a straight feed descent of a
Drill operation ahead of it in the same setup. This is the same reading
of a drill's path that the generator's proof uses. The sheet does not
run the proof and does not run the stock simulation (`render` never
does). Where two drills went down the same XY, the wider one is named.

**Considered and dropped.**

- Printing the `entry:` notes of the cached path. They are free text
  from the motion crate, their numbers do not go through the sheet's
  `mm` helper, and the sheet would depend on their wording.
- Calling `proved_holes` from the sheet. It needs the prior stock grid
  (a stock simulation), which `render` must not run, and it is private
  to `operation`. Three open pull requests of this issue change that
  file.
- Listing the stated holes of each Drill operation ahead as candidates
  when the toolpath is not current. A candidate is not an entry: the
  generator refuses a hole that is too narrow or too shallow. The sheet
  says "not known" and does not guess (the rule that the Auto drill
  cycle already follows there).
- A check of the operation kind in the sheet. The kinds that can set
  the flag are gated where the parameter is checked (`is_sane`). When
  the Slot, the 2D Adaptive and the 3D Pocket get the flag, the sheet
  covers them with no change.

**Not covered.** The "Pre-drilled only" choice (PR #5477) and a typed
point with the "the hole exists" choice are not on `main`; their lines
come with those slices. The operation summary in the UI is not changed.

**Cost to change later.** One module,
`crates/app/src/setup_sheet/predrilled.rs`, and one call in
`setup_sheet/operations.rs`. The sheet has no golden file; the pins are
in `crates/app/tests/setup_sheet/predrilled.rs`.
