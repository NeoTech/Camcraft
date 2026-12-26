# The tool length in the machine checks of camcraft-sim (#9060)

`camcraft-sim check --machine` put the spindle nose at the tool tip. The Z
slide of a real machine carries the gauge line, one whole tool length higher.
A move past the upper Z stop could pass, and a cut near the table could fail.

## The rule

The spindle nose is at the tip plus the whole length of the tool. The length is
flute + shank + holder from `--tools` or the sim job, as for the span of Z
(#5903). `check::gauge` has the one function for it.

The `machine model` check, the `mechanical limits` check and the machine in the
3D pane use the rule. The position in their findings is the position of the
slide, which is what a control shows as the machine position.

## What `--wcs` means

`--wcs` is the machine position of the spindle nose when the nose is at the
zero of the work offset. This is the work offset of a control that has a
positive length in its tool table. A shop that keeps negative tool lengths and
a Z of 0 in `G54` must give the sum, not its `G54` value.

## Reference moves

`G53`, `G28` and `G30` state a place of the gauge line. The reader has one
point, the tip, and it puts the tip there. So the reader marks the start and
the end of each move whose Z is such a place (`ParsedSection::machine_z`), and
`gauge::settle` puts the tip one length lower there. An absolute Z word ends
it. An increment (`G91`) from there does not. A drilling cycle with `G98` that
starts there goes back to it. The intermediate point of a `G28` is a place of
the tip.

Dropped: a second reading of the text of each line in the check. It took the
`G90` or `G91` of the line before in the file, not in the run, so it was wrong
in a subprogram, and it did not see a computed Z (`Z#500`).

This changes the moves that each check and the playback read, not only the two
machine checks. The tip after `G53 G0 Z0` is now where it is on the machine.

## Not known, not guessed

- A tool with no flute or no holder length has no whole length. The machine
  model check is named as not judged for its lines, and so is a Z inside the
  stops. The X and Y stops are judged. Two Z failures are sure without the
  length and still fail: a reference move past a stop, as it states the nose,
  and a tip past the upper stop, as the nose is never below the tip. The machine is not drawn there, and the pane says why.
- The run reads a program as if the length compensation (`G43`) is on at each
  move. A program that cuts before its `G43` is not found by this check.
- The length in the T map is the nominal length. The stick-out of the tool in
  the machine can be different.
- A reference move before the first T word needs no length: it states the
  gauge line only. It is judged.
- The moves at an A index are in the part frame. The mechanical limits name
  them as not judged. Before, they were judged as machine places, which is
  wrong.
- `machine limits` compares `travel` with program coordinates, as before. But
  the end of a reference move is now one tool length lower there. So a
  reference move that is past the stated Z travel by less than the length of
  the tool failed before and passes now. The `travel` of a machine file is a
  limit of the tip, and the tip does not go there. The stop of the slide is in
  `mechanical limits`, which needs a URDF model. With no URDF model, `machine
  limits` names each line where a reference move states a new Z as not judged.
  Such a run ends with NOT JUDGED (exit code 3) and not with a pass. Dropped:
  the nose against `travel`, which is in program coordinates.
- The centre of a G18 or G19 arc that starts at the gauge line goes down with
  its start, as the program states the centre from there. An arc that starts
  there and ends at an absolute Z word joins two heights, and its radius can
  then be different at the two ends.
- The reader leaves out a move that ends where it starts. After `G53 G0 Z..`, a
  Z word with the same number in the work frame moves the slide up by one tool
  length, and no check sees that move. The next move is read at the right
  height.
