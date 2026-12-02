## #4290 - RichAuto A11 post: opt-in G54 to G59 and a manual bit change

**What was decided**

- The post has two new boolean options. Each one states a setting of the
  pendant (`G Code Setup`). The two are off by default.
  - `ReadG54`: the post writes the work offset word `G54` to `G59`, one block,
    before the spindle start, and only when the offset changes.
  - `ReadT`: the post writes `T<n>M06` for a second tool, with three notes
    (the tool, "the control stops here", "measure Z again").
- `workOffsetMax` is 6. Without `ReadG54` the post refuses offsets 2 to 6 by
  name, and the refusal names the option. The engine refuses offset 7 and up.
- The post declares `manualToolChange = ["manual"]`. It writes the change only
  when the machine file states `tooling.tool_change = manual` AND `ReadT` is
  on. Each other case with a second tool is refused by name.
- The first tool of a program writes no change. A repeated tool number writes
  no change.
- A different tool after motion needs `ENDSECTION` first. The post refuses
  the change if the body is still active, including a legacy stream.
- Inch output was not added. The dead inch check in the post was removed. The
  engine still refuses an inch document before any hook runs
  (`programUnits = "mm"`).
- The default output is the same: offset 1 with no G54 word, one tool, mm. No
  existing golden moved.

**Why**

- The post cannot read the pendant. A `G55` word on a pendant set to `Ign G54`
  cuts at the pendant zero. A `T2M06` block on a pendant set to `Ign T` does
  not stop, and the program continues with the old bit. Thus the user must
  state each setting. This is the answer of the post to the rule of #4114 (a
  post that lists a manual mode refuses each installation it is not verified
  for): no A11 installation is verified in the repository, so the stated
  pendant setting is the gate.
- The machine file is the second gate for the bit change, because the notes
  are for a change by hand. A machine with a tool changer must not get them.
- The plain `manual` mode is declared, not `manual-retract-top`. The post has
  no machine-coordinate retract (no G53). It retracts to the clearance plane
  of the operation at the section end, as before.
- The manual change needs the retract and spindle stop at the section end.
  A legacy tool record alone does not supply these steps.
- A one-tool program on a manual machine was refused by the engine before.
  Now it posts, and its text is equal to the default output.
- #1907 found that G21 prevents scale errors on the A11, and no inch program
  of an A11 is recorded. The issue permits the removal of the dead check in
  place of inch output.

**Considered and dropped**

- An automatic section end at a legacy tool change: this would require a
  choice about the retract and the next section. Refusal avoids that choice.
- An `M00` after `T<n>M06`: the audit (#4130) did not confirm that the A11
  reads `M00`. An unknown word can alarm the control.
- The bit change from the machine file alone, without the option: it is not
  safe on a pendant set to `Ign T`.
- An enum option for the offsets: a boolean is sufficient, because the offset
  number comes from the setup.
- Inch output (`programUnits = "mm inch"`, G20): see above. It needs a recorded
  A11 inch program for the number format.

**Not verified**

- The session could not open the A11 manual (the download was not permitted).
  The facts "the manual lists G54 to G59 with `Read G54`" and "the manual lists
  `T` and `M06` with `Read T`" come from the issue text and the audit #4130.
  The word order `T<n>M06` in one block is the ISO 6983 convention. No A11 ran
  these programs.

**Cost to change later**

- Small. The two modes are in `assets/posts/richauto.cps` only
  (`manualChange`, `modeOption`, the offset block in `startSectionBody`). The
  pins are in `crates/post/tests/script_goldens/script_richauto/richauto_modes.rs`
  with two goldens (`read_g54.nc`, `manual_change.nc`).
