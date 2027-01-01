## #10232 - A fixture that stands still beside a table that stays at zero

**What was decided.** On a machine with one rotary of the A/B pair under the
part and the other over the head, the joints of the post can keep the table
at zero while the head turns the tool over (A0 B180 on an A table under a B
head). The post gate then reads a fixture that stands still in the frame of
the path. It does not use the line of the operation. With the table at zero,
the frame of the part is the frame of the machine, so no line is necessary.
The clearance report uses the same rule for its distances.

**Why.** An operation of a rotary kind has a line of its own. About that line,
a tool that points along -Z is a turn of the part by 180 degrees. On this
machine it is a turn of the head. The gate read the clamp as if the table were
at A180, and a clamp that the tool strikes was clear with no message.

**When the line stays.**

- The table turns in one move or more: `machine_path_of` gives the path of the
  machine, as #9778 decided. This does not change.
- The post writes A alone, and A is the table: the table goes to A180 there.
- A move turns C. The table at zero is then not the only thing that can turn
  the part.
- A lone table, or a machine with no tilting head: there the part turns.

**Considered and dropped.**

- To refuse the operation by name. The pose can be read, so a refusal would
  hold jobs that are clear.
- To give no line in `fixture::fixed_rotary_axis_of`. That function has no
  path, and the same machine turns its table for a different path.

**Limit that stays.** The warnings at generation read the line of the
operation, as #9778 says. The live post gate decides.

**Cost to change later.** Low: one function in `fixture_table_head` (app).
