## #10093 - The tap drill may cut the lead-in at the mouth of its hole, and no shoulder beside it

**Decided.** A steep wall above the mouth that the paired tap drill cuts is a
shoulder. The drill gets no allowance, and the post is refused.
- **No lower limit.** The nearest distance of the wall is less than the radius
  of the drill. A wall that stands nearer to the axis is cut more.
- **Each body has its own mouth**: the top of its wall at D1. A body with no wall
  at D1 takes the lowest mouth of the other bodies. So one more body never frees
  a shoulder. The part, each kept part and the raw stock are read as bodies.
- **The raw stock is read alone.** The wall of a cored blank is no shoulder of
  the part.

**The one wall that is free is the lead-in.** It is a band of facets that has
these four properties:
- It starts at the mouth: at D1, or at the top of the band under it.
- It goes round the axis: its facets close the full circle, and each edge has one
  height and one radius.
- It only opens, and at least as much as the band under it.
- What it has over one pitch above the mouth is outside the drill. The credit of
  the simulation has the same limit.

The lead-in is free only if it is **all** that the drill cuts beside the wall at
D1. With a second wall inside the drill, in any body, the hole stays refused.

**Why.** The credit started at the drill radius less half the band of the thread.
A shoulder nearer than that posted with no finding (3.310 mm beside a 6.9 mm
drill). `main` also refuses right jobs: a cone of 1.5 to 2.8 degrees and a fillet
of 6 mm. The forms before this one read each facet by itself. A drafted bore over
a short cone was then a lead-in, and so was a shoulder on one side with a draft
of 2.0 to 2.8 degrees. The rule is that of #10070: a draft that starts at the
wall is part of its metal. It is now read as a whole ring.

**Why the last condition.** `main` has walls that it does not read, for example
one that leans more than 3 degrees. In 2 of 10,000 random jobs `main` refused the
lead-in and did not see such a wall beside it. To free the lead-in posted the cut
of the other wall.

**Counts.** Random jobs in six thread sizes, with a judge that has no code of the
check. The generator is a new one, made from the text of review 6567586921. The
code of that review is not published. The first table is the answer of the drill
alone, at the level of the rule, for 200,000 jobs. 30,162 have no clear answer.
"Refuses" and "posts" are the answers of `main`, then of this change.

| Jobs | both refuse | both post | `main` refuses, now posts | `main` posts, now refused |
|---|---|---|---|---|
| 77,315 wrong | 57,724 | 8,899 | **0** | 10,692 |
| 92,523 right | 3,552 | 86,193 | 1,917 | 861 |
| 30,162 not clear | 16,397 | 11,447 | 326 | 1,992 |

The second table is 4,594 whole jobs of the app, all on the axis of the hole.

| Jobs | both refuse | both post | `main` refuses, now posts | `main` posts, now refused |
|---|---|---|---|---|
| Drill alone, 1,819 wrong | 1,593 | 48 | **0** | 178 |
| Drill alone, 2,775 right | 151 | 2,542 | 59 | 23 |
| Whole program, 1,819 wrong | 1,781 | 32 | **0** | 6 |
| Whole program, 2,775 right | 178 | 2,531 | 59 | 7 |

**Right jobs that are refused** (4,413 of 92,523 in the first table):
- 3,552 stay refused, as on `main`. Each has metal on one side whose cut is less
  than about 0.01 mm, or that is hidden in the wall of the hole.
- 861 are new: 656 have such metal in a second body, 150 in the same body, and 55
  are fillets and cones that the drill cuts by some hundredths of a millimetre or
  less, just over one pitch above the mouth.
- A lead-in with a steep part that opens less than the part under it, where the
  drill cuts both. It has two readings: a lead-in, or a bore of another size.
- A lead-in that is not about the axis, or that is drawn with edges that have no
  one height.
- A cored stock as the source whose hole is between the reduced drill and the
  drill, as on `main`.
- A stock that is a copy of the part: see #10302.

**Cuts that still post, as on `main`.** They are the 8,899 of the first table:
- An outline that stands off the axis, or that leans more than 0.05 (2.87
  degrees), and a wall on one side with such a lean (7,320 are off the axis).
- A narrow wall whose corners all stand at D1, within the fit. It reads as the
  wall of the thread, also when a wide shoulder is drawn as narrow strips.
- A shoulder that ends lower than the mouth, also where a first cone that is
  almost vertical raises the mouth. Flat walls under the mouth are #10266.
- A wall 0.3 to 1.0 mm wide that is cut between two columns of the simulation.
- The parts beside the source come as one list and are read as one body. A plate
  in that list can raise the mouth of its neighbour.

**Point 3 of the issue stays open.** When both readings of a program are clean,
the post reports only the wall refinement of the first one. If the refinement of
the second reading could not run, that is not said. This is from reading only.
It is in the post check (`simulate_program`) and not in the rule for the mouth,
and no job is known that shows it.

**Saved files.** The stamp of a paired drill has a new salt. A drill that was
saved before this change is Stale, and is read again.

**Dropped.**
- To read each facet by itself, with a limit of height: it frees a shoulder on
  one side.
- The highest mouth of all bodies: a plate with a higher hole hides a shoulder.
- To free each lead-in with no regard to other walls: see the 2 jobs above.
- To make the check stricter for the walls that `main` does not read: that is a
  different change, and it would refuse more right jobs.

**Cost to change.** Low: the lead-in is one file in the sim crate
(`tap_mouth.rs`), and the split into bodies is one file in the app
(`tap_metal.rs`). No file format changes.
