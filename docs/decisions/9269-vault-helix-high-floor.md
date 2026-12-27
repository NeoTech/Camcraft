## #9269 - Circular: a vault helix does not start on a floor where stock stands higher than one stepdown

**What was decided.** For a Circular vault:

1. The start of the next helix is read by the law that files the descents
   (`Descents::add`, #8220). This law reads the depth where two orbits meet. The
   band test that was used before refused each helix beside the helix of a
   neighbor ring, because the two share a band of depths.
2. The helix from the floor above is not flown where stock stands more than one
   level step over that floor. There are two such places: the high side of a
   last turn that dropped more than the step, and the core of a ring on which no
   level above flew this helix. The helix from the plunge height is flown there.
   If that one crosses an earlier ring, the operation is refused by name.
3. The first helix on such a core starts at the plunge height over the stock.
4. A Helix transition after a different entry drops at most one stepdown in each
   turn. A smaller stated pitch is kept. This is the rule of #8835.
5. A level link that stays down obeys point 2. It lifts, and the note says so.
6. The rings of a tool that is not centre-cutting are read for crossings with
   each entry, because such a tool flies a helix in place of an arc or a plunge.
7. A lifted helix that drops more than one stepdown in a turn, over a last turn
   that dropped more than that, drops one stepdown in each turn. This is the rule
   of #9163. A core on which no level above flew the helix reads as an endless
   drop, except on the first level of a ring.
8. Where the lifted helix crosses an earlier ring and the operation would be
   refused, one plan with one turn more is tried. It is flown only if each turn
   drops at most one stepdown and the crossing law passes it. A helix that starts
   over a standing core gets this try with plunge height 0 too.
9. A helix that point 7 slows down keeps the limit of 1024 turns that each helix
   has. Past that limit the operation is refused by name. The steep helix does not
   stand in, because it cuts too deep.

**Why point 7.** A low retract plane, or a stated transition pitch, makes the
helix of one level steeper than that of the next one. A tool that is not
centre-cutting flies a helix in place of a plunge or an arc transition, with the
automatic pitch of the entry. Without point 7 such jobs were up to 2.755 mm deep
with a 1.5 mm stepdown, and they posted.

**Why Pass start Auto is in.** Since #9237 the rings of an Auto vault have the
same certificate and the same standing core. One rule for all three orders is
simpler than an exception, and the exception would keep the band test there.

**Why.** The helix from the floor above went over the steep last turn of the
helix above it. It cut up to 3.3 mm with a 1.5 mm stepdown, and the job posted.

**Why points 3 and 4 are in this change.** The issue asks for a reading of a
Ramp entry with a Helix transition. It was deep for a second reason: the core
stood up to the stock. With point 1 alone, a job that the band test refused was
planned, and it cut deeper than one stepdown. A refusal must not become a deep
cut, so the two causes are repaired together.

**Dropped.**

- To refuse each such vault. Most of them can be cut safely.
- To use the depth law for the pocket and the flat disk too. No deep cut of this
  kind is known there, and it would move paths that are correct.
- To limit the pitch of each helix. A helix on the floor of an equal helix cuts
  one stepdown with any pitch (#8835).
- To try one turn more on the first level of a ring. A crossing there is refused
  by name, as before this change.
- To turn the ring start (`ring_phase`) for a tool that is not centre-cutting with
  a Plunge or Arc entry. It would win some refused jobs back, but it moves the path
  of jobs that are correct now. No safety reason asks for it.

**The cost of point 2.** It reads the slope of the last turn, not the stock. In a
sweep of 1008 jobs with a set Pass start, before points 7 and 8, 235 were refused
by name. Without point 2, 145 were refused and 4 cut too deep (up to 2.34 mm with
a 1.5 mm stepdown). Thus the rule also refuses
jobs that can be cut from the floor. A refusal is visible and names a smaller
helix, a wider stepover or a different entry. A reading of the stock under the
helix would refuse fewer jobs, but it is a larger change.

**Two jobs of the #9231 test are planned now.** Helix radius 3 with stepdown 2
about Y 10/3, and helix radius 3 with stepdown 3 about (1/3, 1/7), were refused.
Each cuts one stepdown now.

**The cost of points 7 and 8 in that test.** A different count of turns moves the
depth at which two rings meet. As (helix radius, stepdown, Bottom Z) about Y 10/3:
(3, 3, -18) with Pass start Outside, and (4, 2, -12) and (4, 3, -12) with Pass
start Inside, are planned now. (3, 4, -18) and (4, 2, -12) with Pass start Outside
are refused by name now; each of them was safe before. The two refusals are
accepted: a refusal is visible, and a smaller helix is the way round.

**Limit.** With stock over Top Z, the levels at the top are not equal steps. A
Helix entry with the automatic pitch can then cut more than one stepdown,
because one turn drops more than that. No floor and no neighbor is part of it.
It has its own issue.

**Saved projects.** The scoped salt `stamp_9269` takes each vault. The saved
parameters do not say if the tool is centre-cutting, so the entry is not read.
Such a cache reads Stale once.

**Where the code is.** `ladder_links.rs` and `circular.rs` went over 400 lines.
The descent after a lift is now in `ladder_lift.rs`, and the rules of this decision
are in `vault_helix.rs`. The ring certificate carries the stepdown.

**Cost to change later.** Low: the functions of `vault_helix.rs` and their calls in
`ladder_lift.rs` and `ladder_links.rs`.
