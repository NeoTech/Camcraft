## #10244 - a still clamp on two tables is not read as clear

**What was decided.** When a path leans and the machine has two tables (A and
B both turn the part), or an A/B pair that states nothing for either rotary,
steel that stands still is refused by name. It is not judged on the path in
the frame of the part.

**Why.** That path does not move a clamp that stands still. A clamp the shank
goes through is then clear, and the program posts. One table under one head
already has a machine path. An upright path, a lone rotary and two heads are
unchanged: the frame of the part is the frame of the machine there.

**What was dropped.** Building the machine path for two stacked tables. The
issue allows a named refusal. A wrong path would post a strike that is not
there, or miss one.

**Cost to change later.** Replace `unmapped` in `fixture_table_head` with a
path at the two table angles. The pinning tests accept that path when it
finds the shank and leaves the upright clamp clear.
