## #10093 - A shoulder beside the tap-drill mouth is refused

**Decided.** A steep non-thread wall the paired tap drill cuts is a shoulder
when its nearest plan distance is inside the drill (`near < ring[1]`) and it
rises above the mouth. There is no inner bound (`near > ring[0]`), and no
requirement that a vertex sit past `ring[1]`. Each body is judged against its
own `D1` mouth when it has one, and a body without one against the lowest `D1`
mouth of the other bodies, so adding a second body never frees a wall that
fewer bodies refused. `kept_rejudge` passes the source and kept parts together
to `tap_pair::on_path`.

**Why.** The credit's ring began at the drill radius less half the thread's
band. A shoulder at 3.310 mm or 3.315 mm beside a 6.9 mm drill (reach
3.3175 mm), and one at 3.26 mm beside a 6.8 mm drill (reach 3.2675 mm), stands
inside the drill and outside that start, and a second body with its own `D1`
hole above the shoulder used to raise the shared mouth and free the first
body's shoulder. The drill still cuts those walls.

**Considered and dropped.** Taking `max` over all bodies' `D1` mouths: a plate
with a higher `D1` hole then hides a lower body's shoulder. Taking `min` over
a body that has its own `D1` mouth: that would flag a lower relief room inside
an upper plate's own hole. Widening the all-vertex test the same way: that
test already refuses a wall whose vertices sit in the ring, and shoulders are
read by nearest distance above the mouth. The ear rule of #10085 is not part
of this change: that rule is not in this file on this base, and this PR does
not add it.

**Held, unchanged.** This PR does not free a job that #9909 left held: a coarse
mesh of 16 to 32 sides, a hole narrower than D1, an STI insert drawn at its
minor diameter, or a mouth steeper than the slope.

**Cost to change later.** Putting the inner bound back or raising a body's
mouth from another body would let those shoulders post again.
