## #2224 - the NC reader reads a continuous A axis and G93 (first slice)

**Recommended default, taken unattended** (AGENTS.md "Autonomous Work
Law"). The maintainer can overturn each point below.

- **An option of its own.** `ParseOptions::continuous_a` opens an A word
  beside X, Y and Z on a `G0` or `G1` block, and `G93`. It needs `indexed_a`,
  which states the sense of the axis. Dropped: reading both with `indexed_a`
  alone. A 4th axis that only indexes alarms on such a block, so the refusal
  is an answer there. Each caller of today keeps its refusals.
- **A turning block becomes short lines on the part.** Each has the tool axis
  of the middle of its turn, its NC line and its two A angles
  (`ParsedSection::a_angles`). The stock engine cuts such moves already.
  Dropped: a new kind of move in `cl`. Each reader of a toolpath would have to
  know it.
- **How short.** The tool point stays within 0.005 mm of its true path, and one
  line turns at most 1 degree. The second limit is for the tool, not for its
  point: the axis is held through a line, and a wide tool leans with it. A
  block of more than 100 000 lines (277 turns) is refused.
- **An A block is a motion, not an index.** On this axis a turn with the tool
  in the part cuts. So `G1 A720.` is a ring, and it starts no section.
- **All axes start and end together**, as RS-274 states for `G1`. The same is
  taken for `G0`. A control can move a rapid in another way; the reader does
  not know it, as it does not know it for three axes.
- **The feed.** Under `G93` a move states its speed on the part: the length of
  the block times its F. Under `G94` it states the F word as it stands,
  because controls do not agree on what F means when A turns. A caller must not
  read that one as a speed on the part.
- **Refused by line, as before:** an arc or a canned cycle at an A angle other
  than 0, cutter compensation while A turns, and all of these under `G93`; `G53
  G1` under `G93`; B and C words; `G43.4`.
- **Read-back stays a 3-axis check.** It names a program that turns A as not
  checked, with this option also.

Cost to change later: small. The motion is in `crates/gcode/src/turning_a.rs`.

Provenance: RS-274/NGC (NISTIR 6556) for the motion and `G93`; ISO 841 for the
sense of A; the textbook bound for the error of a chord.

## #2224 - the check and the window read a continuous A axis (second slice)

**Recommended default, taken unattended.** The maintainer can overturn each
point below.

- **A flag of its own.** `camcraft-sim check --continuous-a +X|-X`, and the
  same for `camcraft-sim-window`. It stands in place of `--indexed-a`; both
  together are refused. Dropped: one flag for both. The refusal of an A word
  beside X is right for a 4th axis that only indexes.
- **What is judged.** The stock, the holder law and a stopped spindle on the
  part, short move by short move, each with the tool at the middle of its turn.
  Also a turn with no other axis: on this axis it is a motion. The X, Y and Z
  travel at the program words, the whole line as one move.
- **The lean of the tool.** The true tool leans by at most 0.5 degree from the
  judged one. 60 mm over the tip that is 0.5 mm, which is less than the usual
  cell of the stock. The check states no smaller distance.
- **What is named as not judged:** the feed and the A travel of a turning line,
  and the fixtures and the machine model on each move that is not at A0. So a
  program that turns A never exits 0.
- **A feed down with a turn.** The entry check names it as not judged when it
  goes along the tool axis steeper than a ramp. This includes a tool that
  stands still beside the A axis while the part comes up to it.
- **One finding for a line.** A turning line is many short moves; a rapid
  through the part, a holder hit, a stopped spindle or a travel fault of it is
  stated one time.
- **No guessed start.** A turn before the first move of X, Y or Z has no known
  tool position. It is named, and it cuts nothing. When the first move turns A
  also, only its end is judged, and `--start` cannot start it.
- **It is slow on many turns.** One short move costs about 15 ms (a release
  build, a bar of 80 x 20 x 20 mm, cells of 0.6 mm), so ten turns take about
  one minute. Almost all of it is the cut of a tilted tool in the stock engine.
  Dropped: coarser moves, which lean the tool more. A faster cut is work in
  `crates/sim`.
- **The picture** turns the part at each short move and keeps the tool on the
  line of the program. A turn with the tool still takes the time of its path on
  the part. The machine is not drawn while the part is turned (#2592).

Provenance: RS-274 / ISO 841 for the A axis; the textbook rotation about X.
