## #10093 - A shoulder beside the tap-drill mouth is refused

**Decided.** A steep non-thread wall the paired tap drill cuts is a shoulder
when its nearest plan distance is inside the drill (`near < ring[1]`) and it
rises above the mouth. There is no inner bound (`near > ring[0]`), and no
requirement that a vertex sit past `ring[1]`. Each body is judged against its
own `D1` mouth when it has one, and a body without one against the lowest `D1`
mouth of the other bodies, so adding a second body never frees a wall that
fewer bodies refused. Facets of a shallow outward slope (`is_flaring_radial`,
non-vertical and radially aligned, starting at `(own, mouth)` or continuing
from it) are part of the mouth rather than a shoulder, but only up to one
pitch above the mouth: what such a facet has higher than that must be outside
the drill, as for the credit. So shallow lead-ins (1.5 to 2.5 degrees) and
large fillets (6 to 8 mm) post, and a drafted bore of another size above a
short cone is refused. Only finished parts
(never raw or cored stock when `!part_solid`) are passed to `tap_pair::on_path`
in `generate` and `kept_rejudge`. `kept_rejudge` passes the kept parts to
`tap_pair::on_path` so multi-part setups judge each body apart.

**Why.** The credit's ring began at the drill radius less half the thread's
band. A shoulder at 3.310 mm or 3.315 mm beside a 6.9 mm drill (reach
3.3175 mm), and one at 3.26 mm beside a 6.8 mm drill (reach 3.2675 mm), stands
inside the drill and outside that start, and a second body with its own `D1`
hole above the shoulder used to raise the shared mouth and free the first
body's shoulder. Passing `material.facets` when `!part_solid` caused cored
stock walls to trip `other_wall_of` even when the finished part had no
shoulder. Omitting the mouth-slope check caused the first steep facet of a
1.5–2.5 degree lead-in or 6–8 mm fillet to trip `!r.iter().all(own)`.

**Considered and dropped.** Taking `max` over all bodies' `D1` mouths: a plate
with a higher `D1` hole then hides a lower body's shoulder. Taking `min` over
a body that has its own `D1` mouth: that would flag a lower relief room inside
an upper plate's own hole. Widening the all-vertex test the same way: that
test already refuses a wall whose vertices sit in the ring, and shoulders are
read by nearest distance above the mouth. Restoring `r.iter().any(|r| *r >=
ring[1])` alone: that frees the narrow rib pinned in `tap_bore_tests.rs`. The
ear rule of #10085 is not part of this change: that rule is not in this file
on this base, and this PR does not add it.

**Not closed.** The test reads each facet by itself. A shoulder on one side
of the hole that starts at D1 with a draft of 2.0 to 2.8 degrees, up to one
pitch high, reads as a lead-in and posts (cuts of 0.046 to 0.129 mm, review
6567586921 of PR #10148).

**Held, unchanged.** This PR does not free a job that #9909 left held: a coarse
mesh of 16 to 32 sides, a hole narrower than D1, an STI insert drawn at its
minor diameter, or a mouth steeper than the slope. Thin shoulders (0.3–1.0 mm
wide) whose cut falls between column centres by 0.03–0.10 mm still post as on
`main` (column spacing limit).

**Cost to change later.** Putting the inner bound back or raising a body's
mouth from another body would let those shoulders post again.
