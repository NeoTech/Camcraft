## #9868 - A lone table is read on the ways that it turns

**What was decided.** On a machine whose only rotary is a table, a fixture
that stands still is judged on the turns that the table makes, not on the
letters of the path where the two differ.

**A lone B table that can wrap is read both ways round.** A move that turns
it a half turn or more is read on the way of the letters and on the other way
round to the same pose, as #9841 reads a table under a head. The rule of
#9841 decides which tables can wrap: a stated `rollover` decides, and with
none stated a travel shorter than a whole turn keeps the one way. A strike on
the other way only is refused with the text of #9841, which names the table
and `rollover`. A lone B that does not state what it turns reads both ways as
a table, and is refused by name unless the two cases agree, as before.

**A lone A table is read by its angle about X, also across A90.** The
canonical letters jump from B0 to B180 there, so a move from A89 to A91 left
the plane of the table and was refused with "no turn about its line stands
the tool upright". The table turns 2 deg. The gate now walks such a move in
the pieces of #9863 (`swing_pieces`), which do not go over a pole. A pose that
is off the plane of the table is still refused by name.

**One limit for the plane of the table.** A pose within the sine of 0.0005
deg (8.7e-6) of the plane, half a step of the three decimals of the posted
angle, is in it: it posts as the same angle (#9823). This is
`verify::PLANE_TOL`, which `swing_pieces` uses too.

**Not decided here.** The clearance report and the warnings of the
generation read the path letters for these moves, as before; the post gate is
the floor that reads both ways.
