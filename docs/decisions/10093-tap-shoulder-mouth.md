## #10093 - A shoulder beside the tap-drill mouth is refused

**Decided.** A steep wall the paired tap drill cuts, that is not the thread's
own wall, is a shoulder when its nearest plan distance is inside the drill.
The test is that distance against the outer bound of the credit alone. There
is no inner bound. The mouth that the wall must rise above is the highest own
wall of every body, so a shoulder drawn in a second model is seen.

**Why.** The credit's ring began at the drill radius less half the thread's
band. A shoulder at 3.310 mm or 3.315 mm beside a 6.9 mm drill (reach
3.3175 mm), and one at 3.26 mm beside a 6.8 mm drill (reach 3.2675 mm), stands
inside the drill and outside that start. The program posted with no finding.
The drill still cuts that wall.

**Considered and dropped.** Widening the all-vertex test the same way. That
test already refuses a wall whose vertices sit in the ring, and the named
shoulders are cuboids read by nearest distance. Changing which reading is
kept when the first judge and the strict second judge are both clean. When
both are clean the result stays the first reading, so a strict unrefined flag
is not kept. The ear rule of #10085 is not part of this change: that rule is
not in this file on this base, and this PR does not add it.

**Held, unchanged.** This PR does not free a job that #9909 left held: a coarse
mesh of 16 to 32 sides, a hole narrower than D1, an STI insert drawn at its
minor diameter, or a mouth steeper than the slope.

**Cost to change later.** Putting the inner bound back would let the shoulders
at 3.310 mm and 3.315 mm post again.
