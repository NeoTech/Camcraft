## #3568 - Multi-Axis Deburr Axis4 reads the machine's tilting rotary

**Decided.** The `Axis4` mode of the Multi-Axis Deburr keeps the tool axis
square to a rotary line that comes from the mounted machine. Before, the
line was always A about X. `multiaxis_deburr_op::axis4_rotary` chooses
the line from the machine's rotaries that state an `axis` vector:

1. No machine, or no rotary with a stated vector: X, as before. This is
   the unstated-limit law of `rotary_gate::rotary_letter`.
2. A rotary on the X line (cosine 0.999 or more): X. This keeps the
   old result on each built-in machine with an A, for example the
   Tilt-head 5-axis (A and B), and the posted goldens do not move.
3. Else exactly one rotary square to Z (a Z part of 0.0447 or less):
   that line, for example a B head about Y.
4. Else the generate refuses by name. The message names each stated
   rotary and its line. The two cases are "no rotary that tilts the
   tool axis" (a C alone) and "more than one tilting rotary off the X
   line".

`Axis5` reads no rotary and the law never refuses it. The kernel takes
the line as `AxisDeburrParams::rotary` and refuses a line that is not
unit length at the door.

**Why.** The issue asks for the rotary axis from the machine, and a
refusal by name where the machine has a different axis. A table or head
that tilts only B got a program that turns A. The later machine check
refused it with a general message, or a different post path saw it.
Now the ride is posed about the line that the machine can turn.

**Dropped.**
- Read the letter when the file states no vector. The machine schema
  says that a rotary is stated, not guessed from its letter.
- Refuse each machine with two tilting rotaries. The Tilt-head 5-axis
  has A and B, and its Axis4 program (A only) is a pinned behaviour.
  A on X is a correct choice there.
- Turn the machine line into the part frame (WCS yaw or a setup
  frame). The rotary kinds compare the world line to the machine line
  in the same way. A later change can add the frame to the two laws
  together.

**Cost to change.** Small. The choice is one function in the app crate.
The kernel only reads a unit line.

Items 1 and 5 of #3568 stay open: the box and rest stock model, and the
open questions that need a build or a machine.
