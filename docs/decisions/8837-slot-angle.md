## #8837 - V2 Trochoidal Slot: the contact angle is read by geometry

**Decided.** The V2 Trochoidal Slot reads its contact angle with
`v2_contact.rs` (#7791), not with the grid meter `quality::measure`. The
maintainer session ordered this issue (coor seq 168378). It is a must before
the post hold of V2 goes (audit of #8805, coor seq 168719).

- **Why.** The grid meter reads a straight move each 0.3 mm, so it steps over a
  peak just before the end of the move, and on arcs its reading changes with
  the size of the cells. A path was accepted at up to 8.4 degrees over the
  engagement limit, and its note gave the low number as "measured".
- **How exact the new reading is.** Its points stand 0.01 mm outside the rim, so
  a wall that the tool only rubs reads a few degrees, and a chip thinner than
  that does not count. A finer reader of the review of #8936 read up to 1.1
  degrees more on tools of 4 mm and larger, and up to 3.9 on tools of 1 and
  2 mm. So a tool under 6 mm is now read finer, in proportion to its radius.
- **A tight arc is read by its turn too**, once for each degree. On the lead-in
  arc of a return (a radius of 0.41 mm), 0.1 mm of path is a turn of 14
  degrees, and the reader stepped over the peak: the 20 mm slot at a limit of
  60 was planned with 59.5 degrees, where a finer reading gives 63.0 at the
  same place. The independent reader of the tests found it, and it now reads
  such an arc by its chords.
- **The search for the step** goes on where a smaller step does not lower the
  angle, because the angle can fall again after that (pre-read of #8936: 9.5 mm
  slot, limit 70: refused before, now planned at 0.164 mm). If no step holds the
  limit, the refusal names the least angle that was read, its step and its
  place. The bound of 400 strokes is the reason only where the user's own step
  is over it. A slot that is refused takes up to 12 plans; a
  try ends where it gets to the least angle so far. Where the next smaller
  step still has a path, the refusal says to try one.
- **The note of a smaller step** names its true reason: the limit, or no way
  to turn back at a larger step.
- **One gate for the proofs** (`trochoid_v2_step::proved`): the angle on the
  whole path, the walls and the floor of each level, the lifted returns, and
  one chain of moves. A test spoils a path between the plan and this gate.
- **A rest of up to 0.001 mm2 on the floor is rounding.** The swept area left
  loops that printed as 0.0000 mm2 in narrow slots (8 mm in 9 mm), and the
  finished path was refused for them.
- **The island proof reads each move below the top of the pocket** (#8874), not
  only those on the floor of a level, and an arc along its whole length.

**Cost.** The true angle asks for smaller steps, so there are more strokes. The
slots of the review (tool 6 mm, slot of 20 mm):

| Width, step, limit | Angle in the review | Now |
|---|---|---|
| 8 mm, 0.4 mm, 90 | 94.4 | 87.0 at a step of 0.320 mm |
| 9.5 mm, 0.8 mm, 90 | 98.5 | 89.5 at a step of 0.512 mm |
| 12 mm, 1.2 mm, 90 | 92.8 | 85.5 at a step of 0.614 mm |
| 20 mm, 1.0 mm, 60 | 68.2 | refused: 62.5 is the lowest |

**Known limit.** A slot of 8 mm in 9 mm (10 in 11, 12 in 13) plans from a step
of 0.2, 0.4, 0.5, 1.2 or 1.6 mm, but not from 0.635, 0.8 or 1.0 mm: no
turn-back is found at the steps that are tried from there. The refusal names
these steps and says that a different one can have a turn-back. It does not say
that the slot is too narrow. It is a refusal and no wrong path.

**Dropped:** a margin on the limit with the grid meter (it hides an error that
has no fixed size); a finer grid (a smaller cell does not change the 0.3 mm);
a change of `quality::measure` (other operations and their laws read it).
