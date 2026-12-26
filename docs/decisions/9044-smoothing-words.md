# Smoothing words and the Haas G80 in the G-code reader (#9044)

The reader stopped at words that are in most programs for a Haas or a FANUC.
This slice reads three of them.

## G80 on a Haas

The Haas mill G-code list puts `G80` in group 09, as the FANUC table does
(#4721). A `G0` can then stand on the same block. The `haas` dialect now sets
`g80_in_cycle_group`. LinuxCNC documents `G80` in modal group 1 and permits
one code of a group on a line, so `linuxcnc`, `tormach` and `rs274` still
refuse the block.

## G187 and G5.1

- They move no axis, but they change how the control rounds corners. So they
  are not dropped: each one is an event of the parse
  (`ParsedProgram::smoothing`) and a path-control statement
  (`path_tolerances`), as `G64 P` is.
- `G187 E` states the maximum corner rounding, so it is the tolerance of the
  statement. `G187` alone, `G187 P` and `G5.1` state none. The path tolerance
  rule of the read-back then says that the cut has no tolerance.
- `G61` stays in force over a smoothing word. A `G64` after `G187 E` states
  its own tolerance or none. The rule can then ask for a tolerance that the
  control still has, but it does not pass a cut that has none.
- The smoothing words stand on their own block. `P`, `Q` and `R` have other
  meanings beside a motion or a cycle code, and the reader does not guess.
- `G5.1 Q2` and other `Q` values are refused: the control can then make a path
  that is not the programmed path.

## The report

`camcraft-sim check` names the blocks in a note, not as "not judged". The
checks judge the programmed path on every control, also under `G64`, which
rounds corners too. A "not judged" for the smoothing words only would say that
other programs are followed exactly.

## Not in this slice

The extended work offsets `G154 P` and `G54.1 P` (part 3 of #9044).
