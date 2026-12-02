## #4983 - The Rotary Parallel Bottom test reads the real contact

**What was decided.** The generator is not changed. The test
`rotary_parallel_generates_radial_axes_and_verifies_clean` holds each cut to
the Bottom with `rotary_contact::bottom_bound`
(`crates/app/tests/operations/rotary_contact.rs`). The bound has two rules,
and it applies them to each cut:
- The model point nearest the ball centre is at or over Bottom - tolerance
  (-4.1). This is the rule that `main` added for #4984. It stays as it is.
- A ball that touches nothing (its centre more than radius + tolerance from
  the model) also keeps its tip at or over -4.1. This closes the class that
  the review of 2026-11-30 found: a feed fully under the Bottom that touches
  nothing.

The pin `bottom_bound_refuses_a_cut_under_the_bottom_that_touches_nothing`
holds the second rule. It uses the review's fake feed at (0, 0, -20) on the
laid bar, and a flat model where the nearest point is over the Bottom but the
tip is under it.

**Why.** The test took the posed tip as the place where the ball touches the
bar. That is exact only on a truly round bar. The fixture is a 16-gon. PR
#4866 (#4686) changed half B to read the Bottom at the model point nearest the
ball centre. The one move that the old test refused touches the bar at
z = -4.09995, inside Bottom - tolerance (-4.1), while its posed tip stands at
z = -4.184. The program is the one that #4686 decided.

The earlier head of this PR counted the cuts that touch the bar and asked for
9 of each 10. The review showed that a cut that touches nothing passed that
check. `main` then merged a per-cut nearest-point rule (#4984). The merge of
`main` into this branch keeps that rule without a change and adds the
no-contact tip rule to it.

**Considered and dropped.**
- Keep this PR's own contact helper (`common/contact.rs`) and its 9-in-10
  count. The count is weaker than the per-cut rule of `main`. The helper had
  no other user, so it is removed.
- Put the radial reading back in `over_bottom`. This reverts #4686: a flat at
  the Bottom stays uncut again.
- Keep the tip assertion for each cut. At an end face the tip of a touching
  ball can stand a full ball radius under the touch, so the tip rule applies
  only to a ball that touches nothing.
- A finer bar in the fixture. Other assertions of the suite read the 16-gon.

**Cost to change later.** One test and one helper function. If the
maintainer wants the radial reading on a coarse round bar, that is a change of
`over_bottom`, and this test is then read again against that rule.
