## #10244 - a still clamp on two tables is not read as clear

**What was decided.** When a path holds one tilt and the machine has two
tables (A and B both turn the part), or an A/B pair that states nothing and
is not a tilting head, steel that stands still is refused by name. It is not
judged on the path in the frame of the part. A lean whose letters change
stays in that frame, and so does a tilting head that states nothing.

**Why.** A held tilt does not move a clamp that stands still. A clamp the
shank goes through is then clear, and the program posts. A sweep (B -180
then B 180) is a different letter pair: the seam hit of two tables is that
reading. A tilting head that saved no `turns_part` reads as a head (#9702).
One table under one head already has a machine path. An upright path, a lone
rotary and two heads are unchanged.

**What was dropped.** Building the machine path for two stacked tables. The
issue allows a named refusal. A wrong path would post a strike that is not
there, or miss one.

**Cost to change later.** Replace `unmapped` in `fixture_table_head` with a
path at the two table angles. The pinning tests accept that path when it
finds the shank and leaves the upright clamp clear.
