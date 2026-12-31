## #10121 - LinuxCNC: whole turns taken off A inside an operation

**What was decided** (the reporter's option 1 of the issue, for the LinuxCNC
post only):

- **Where.** The post unwinds, not the toolpath. On the first straight move
  after a rapid, the post reads the run to come. If that run does not fit in
  the A travel from where A stands, and fits a whole number of turns away, the
  post retracts to the safe Z at the end of the rapid, writes `G0 A` by whole
  turns, and returns to the same X Y and then the same Z.
- **A run that fits is never unwound.** A program that `main` posts is the
  same text.
- **The engine states the run.** A script that declares
  `rotaryRunAhead = true` gets `RunAhead` on the first move after a rapid: the
  stated A B C of the moves up to and with the next rapid
  (`crates/post/src/post/rotary_run.rs`). A script that does not declare it
  gets the stream unchanged.
- **Which turn.** Of the turns that fit, the one that puts the run nearest the
  middle of the travel; of two as near, the one more turns away. One unwind is
  at most ten turns past the fewest that fit (`A_UNWIND_TURNS`).
- **No note in the program.** The unwind is three rapid blocks after the
  retract. The index between sections writes no note either.
- **Limits.** A run that starts with an arc, or with no rapid before it, is
  not unwound and is refused by name as before. So is the first angle of a
  section (the index). Retract None has no safe Z: the index is refused first.
  Tormach and Haas posts are not changed. The simulation and the cycle time do
  not show the unwind moves.

**Why.** Rotary Contour turns A one whole turn the same way for each ring. A
machine without `WRAPPED_ROTARY` counts A on, so a long operation passes the
stated travel and was refused, with no setting that makes it post. A whole
turn at the safe Z leaves the part as it stood.

**What was considered and dropped.**

- **Unwind in the toolpath**, as the C axis does (`crates/cl/src/cl/rotary_unwind.rs`),
  or shorter chains in `rotary_contour_rings.rs`. Dropped for this PR: the
  travel and the counting law (`WRAPPED_ROTARY`) belong to the machine and its
  post, and the other 4-axis posts wrap A or count it in their own way.
- **Guess the next run from the last one** (the first two heads of the PR). It
  wound A to the end of a narrow travel and refused jobs that `main` posts
  (to-and-fro rings). The post cannot tell rings that turn back from rings
  that go on without reading the run.
- **The fewest turns that fit.** Rings that go on the same way would then lift
  and plunge once for each ring after the first. From the middle, a travel of
  -3600..3600 gives ten rings for one unwind.
- **Always the middle, with no limit.** On a travel such as 0..99999 one ring
  cost 139 turns at the safe Z.
- **The span computed in the engine.** The tool angle and the short-way law
  (`toolAngle`, `indexFor`) are the post's. The engine states the letters only.

**What it would cost to change later.** The rule is one function of the post
(`unwindA`) and the tests of `linuxcnc_rotary_a/unwind.rs` and
`unwind_choice.rs`. Another post that wants the unwind declares the flag and
brings its own rule. A change of `RunAhead` (for example the span in place of
the poses) changes `rotary_run.rs`, the property row in
`docs/CNC-INTERMEDIATE.md` and the reference page.
