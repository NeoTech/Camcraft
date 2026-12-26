## #9163 - 2D Contour: the second helix cuts one stepdown over the steep floor of the first

**What was decided.** On the bore side of a 2D Contour, a helix reads the drop
of one turn of the last helix that landed on the same orbit. Where that turn
was steeper than its own, and its own turn drops more than one stepdown, each
of its turns drops at most one stepdown. Each other helix keeps its turns.

**Why.** The turns of a level are a whole number, so the real drop of one turn
is not the same on each level. With plunge height 5, stepdown 4 and helix
radius 3, the first helix goes 5 mm down in one turn, and the second one 9 mm
in two turns of 4.5 mm. With `up` the drop of one turn above and `own` the drop
here, the last turn cuts up to `stepdown + up - own`, and never more than
`own`. So only `up > own > stepdown` is over one stepdown, and `own` at one
stepdown or less is safe. The first turn of a descent has no earlier turn of its
own over it. The pre-reads of PR #9185 calculated that turn: it starts the plunge
height over the floor and stays within one stepdown too.

**The fault is wider than the issue.** The application posted these jobs with
no warning, measured on a plate with a 40 mm hole and plunge height 5:

- no stock over Top Z, Helix transition with its own pitch of 4 mm, helix
  radius 3.5: 2.913 mm with a 2 mm stepdown;
- 2 and 3 mm of stock over Top Z, helix radius 4: 4.437 and 4.468 mm with a
  4 mm stepdown. The application states the top of that stock, so a stated top
  does not prevent the fault.

The pre-reads of PR #9185 found one more state: entry Plunge, Ramp or Arc, Helix
transition, level link Retract, 4 levels. #8835 holds only the helix onto the
second level, and the fourth level cut 3.623 mm with a 2.5 mm stepdown.

With the 4 mm of stock of the issue the application also states the top, and
that job cut one stepdown. The repair covers each state.

**Dropped.**

- To hold the first helix to the turn of the next level, as the scope comment
  on the issue proposed. The first level does not know the next plane, and
  five callers had to state it. The level below reads the moves that were
  flown, so it needs no new input.
- To start the first helix over the top of the carried stock. The application
  finds that stock by the place where the rapid stops, as #9133 says.
- One stepdown for each turn of each helix. It is safe, but it changes jobs
  that already cut one stepdown.

**Saved projects.** The scoped salt `stamp_9163` takes a bore-side 2D Contour
whose later levels go down by a helix, with each entry. Its cache reads Stale
once, also where the path does not change: the drop of a turn is not known
before the path is generated. Each other operation keeps its stamp.

**Limit.** Beside a "Do not touch" item, a helix that crosses an earlier entry
is fed straight down to the plane, and starts on the steep floor of the extra
pass. It can still cut 4.4 mm with a 4 mm stepdown (measured by a pre-read of
PR #9185). That is #8658 and #8924, and PR #8807 is open for it.

**Not changed here.** 2D Pocket, Circular and the 3D ladder also count whole
turns for each level. By reading, a 2D Pocket clears its whole floor on each
level, so no steep floor stays for the next helix. None of them was measured.

**Cost to change later.** Low: `floor_drop` and one condition in
`contour_bore_helix.rs`.
