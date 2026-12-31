## #10231 - A fixture beside a rotary whose level line is a little off X or Y

**What was decided.** A machine has an A and a B rotary, and the stated line of
one of them is level and up to about 2.6 degrees off X or Y. The solver takes
such a line as if it were exact. A job with a fixture is now refused by name when
that rotary is used: "the line of its B rotary is not along +Y, so the tool does
not stand where the path says". This holds for a fixture that rides the part and
for one that stands still, in the post gate and in the clearance report.

This is the rule that #10211 made for a line that leans out of level
(`fixture_lean_line::poses_read`). It now asks each line that is off, and not only
one that leans. So this file replaces the limit "A level line that is a little off
X or Y" of `10211-open-rotary-record.md`.

**Why.** One rotary that tilted alone was read about the exact line, with no
message. With a B head on `[0.0432, 1, 0]` at B-60 the tool stands about 2 degrees
beside the pose that was read. A box 0.2 mm inside the tool was clear, for a feed
and for a rapid, for the two kinds of fixture.

**The limit, and its reason.** No new number was made. A rotary counts as not used
when its stated line and the exact one hold the tool on one axis to 0.001 degrees
(`SAME_WAY`), at each angle that it goes through. That is the step of an angle in a
program, and the limit of #10211. So these jobs keep their verdict:

- the rotary stays at zero, or at a whole turn;
- a head on a level line is held at B180: half a turn stands the tool on its head.
  A table at half a turn is refused. It takes the part with it, and a point 42 mm
  from the origin was 3.4 mm beside the place that the program has;
- the line is so near to X or Y that the error is under the step of the program.

**Checked.** The random run of #10211, with its own kinematics, on level lines
that are 1 to 2.5 degrees off. The strikes that pass with no message:

| Fixture | Jobs | Before | Now |
|---|---|---|---|
| rides the part | 3,000 (the test) | 2 | 0 |
| rides the part | 20,000 | 4 (the issue) | 0 |
| stands still | 20,000 | 3 (the issue) | 0 |

With exact lines no job is refused, as before. A second random run compares each
path with the pose of the machine: no wrong path passes, and no right path is
refused.

**Right jobs that are held now.** A job with a fixture that the tool does not
touch is held too when it uses such a rotary. The program itself has the wrong tool
axis there, so a clear fixture is no proof. No file in `assets/machines` states
such a line. The way out is to state the exact line, when the machine has it.

**Considered and dropped.**

- To read the tool about the stated line and to judge the job. The program has the
  angles for the exact lines, and a clear fixture would let the wrong axis pass.
- To refuse the line in the solver or in the machine check. That covers the program
  without a fixture too, but it changes what each post accepts. It is a change of its
  own.
- To keep the verdict of a line along -X or -Y on each post. Only a post that writes
  A alone gives the word its sign, so there an A along -X keeps its verdict. A post
  that writes the joints gives no sign. With a travel that sends the rotary through
  half a turn, the machine goes the other way round from the one that is read (the
  review of #10277). So a rotary that such a post uses has to stand on +X or +Y.

**Limits that stay.**

- A job with no fixture still posts with the tool axis up to about 2.5 degrees off.
- A machine with one rotary only, or with a pair that the solver does not take, is
  not asked here.

**Cost to change later.** Low: one function in `fixture_lean_line` (app). No stored
field and no file format changes.
