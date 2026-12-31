## #10244 - a still clamp on two tables is not read as clear

**What was decided.** A machine with two tables (A and B both turn the part),
or an A/B pair that states nothing, has no machine-frame path for a lean.
That pair includes a tilting head whose saved file omits what its rotaries
turn (#9702). Steel that stands still is judged in the frame of the part. A
strike found there stays a strike, in the findings and in the clearance
report (#8225, #9702). A clear there is refused by name, by the post and by
the clearance report. The refusal says to load the machine again only when
neither rotary states what it turns. A stated tilting head, one table under
one head, an upright path, a lone rotary and two heads are unchanged.

**Why.** Missing work lengths are not a tilting head. A file saved before
#804 can be two nested tables, and a lean whose letters change is the same
gap as a held tilt: the shank can stand in a clamp the part frame misses,
and the program posts. Refusing every lean would also hide a strike the
part frame already has. The post refuses only the clear.

**What was dropped.** Building the machine path for two stacked tables. The
issue allows a named refusal. A wrong path would post a strike that is not
there, or miss one. Skipping the machine-path read when a turning chain is
present was left out: that read is what names a half-stated pair.

**Cost to change later.** Replace `standing_not_proved` with a path at the
two table angles. The pinning tests accept that path when it finds the shank
and leaves the upright clamp clear.
