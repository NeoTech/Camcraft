# #7783 - the front-count bound of the distance field

## What was wrong

`Walls::reach_bound` was the largest root length plus the diagonal of the
box of the walls. That is an upper bound of g, and the front-count check
in `fronts::all` multiplies it by the roots and the edges before it builds
a front. On a rectangle with two round islands the diagonal bound is about
twice the largest g. Five entry points of #7783 were refused with
`DIST_TOO_MANY` (0.5 to 3 percent over `MAX_DIST_WORK`) while the fronts
they make, and their run time, stay with the accepted entry points.

## Chosen

The bound is the largest `d(root) + |root - corner|` over the roots and the
four corners of the box. A point of the region lies in that box, and its
last bend is a root (S is a root of length 0), so this is still an upper
bound of g. It is at most the diagonal bound: no entry the diagonal bound
accepted becomes a refusal. `MAX_DIST_WORK` stays 2e9. The check still runs
before any front.

The readings of the diagonal bound in `4895-b1-distance-field.md` (111
fronts, the step 0.5 under 2e9, the step 0.4 over it) stay the readings of
that bound. The corner bound is lower.

The law `distance_field_accepts_two_round_islands_within_the_work_bound`
pins the entry (40.4503, -21.7711): the clearing region of the issue (loops
of 4, 1440 and 1440 points), 65 fronts, and the constant 2e9. Control 4 at
the step 0.002 still refuses before any front.

## Dropped

- Raising `MAX_DIST_WORK`. The constant waits for the maintainer
  (`docs/decisions/4895-b1-distance-field.md`, item 1).
- Counting work inside the front loop and refusing only once it passes
  2e9. That builds fronts before the refusal. The law
  `distance_field_refuses_more_work_than_its_bound_before_any_front`
  forbids it.
