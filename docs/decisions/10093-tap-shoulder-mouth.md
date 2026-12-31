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
D1. With a second face inside the drill, in any body, the hole stays refused.

**What is no such face** (review 6571600403, decision 8247731290). In doubt the
answer of `main` stays.
- **A body with no wall at D1 has nothing that is free**: each of its faces is
  metal. A wall at D1 must go round the axis. A piece on one side is no wall.
- **A leaning face is the floor of the hole only at the foot of the wall at D1 of
  its own body.** Its high edge is there. From there it goes outward (a chamfer at
  the open end), or at least half of the way to the axis and not higher than the
  point of the drill. A face that turns back sooner is a ridge.
- The lean alone never takes a face out of the check. Before, each face under the
  foot that leaned more than 0.6 was "floor". A second model with no wall at D1
  had no foot, so all its leaning faces were free.
- A face is also read where only its middle is in the drill, and not its edges.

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
| 30,162 not clear | 16,441 | 11,149 | 282 | 2,290 |

The second table is 4,594 whole jobs of the app, all on the axis of the hole.

| Jobs | both refuse | both post | `main` refuses, now posts | `main` posts, now refused |
|---|---|---|---|---|
| Drill alone, 1,819 wrong | 1,593 | 48 | **0** | 178 |
| Drill alone, 2,775 right | 151 | 2,542 | 59 | 23 |
| Whole program, 1,819 wrong | 1,781 | 32 | **0** | 6 |
| Whole program, 2,775 right | 178 | 2,531 | 59 | 7 |

The third table is a second generator, 800,000 jobs at the level of the rule: one
to three leaning faces, ridges, slabs and collars, in the part and in one or two
more bodies, over, beside, across and under the hole. The faces lean 0 to 0.98,
half of them 0.5 to 0.72. The holes have 12 to 128 flats, and 8 % are out of plumb.
The shapes stand near the drill on purpose, so the shares are not those of a shop.

| Jobs | both refuse | both post | `main` refuses, now posts | `main` posts, now refused |
|---|---|---|---|---|
| 453,211 wrong | 181,523 | 77,319 | **0** | 194,369 |
| 327,154 right | 47,580 | 112,115 | 8,688 | 158,771 |
| 19,635 not clear | 7,408 | 3,142 | 16 | 9,069 |

The rule before this repair posted 2,139 of these wrong jobs that `main` refuses.
The 16 cut less than 0.01 mm of metal that is not in the fit. Of the 158,771, the
rule before this repair refused 141,019 too.

**How the judge reads D1.** Metal within the fit of 0.02 mm of D1 is the wall of the
thread. A full ring there, such as a flange or a second plate with its own hole at
D1, is a hole of the thread with its chamfer, also over a lead-in. `main` posts it
where the lower hole has no lead-in. To refuse it over a lead-in was tried. It held
1,208 more right jobs of 46,000 that `main` posts, so it was dropped.

**Right jobs of the third table that are refused.** By kind, in one half of the jobs:
79,595 that `main` posts, and 23,799 that it refuses too.

| Kind | `main` posts | `main` refuses too |
|---|---|---|
| Metal beside the point of the drill, where it has not its full radius | 22,140 | 6,161 |
| A hole with 12 or 24 flats | 21,291 | 3,249 |
| Metal of a second body behind the wall of the hole | 18,722 | 9,615 |
| A slab that the drill cuts higher than the judge reads | 9,064 | 1,788 |
| Metal of the part that is drawn into the wall of the hole | 4,600 | 2,101 |
| Not sorted | 3,693 | 854 |
| A hole out of plumb | 85 | 31 |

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
- A slim lead-in that is drawn with few flats. The chord of a coarse wall stands
  farther inside D1 than the fit. M8, a 6.8 mm drill, a lead-in of 2 degrees with
  24 flats: `main` posts it, and now it is refused. From 32 flats on it posts.
- A cored stock as the source whose hole is between the reduced drill and the
  drill, as on `main`.
- A stock that is a copy of the part: see #10302.

**The way on for a person whose right job is refused.** The message is "Drill1: move
1 cuts past the finish surface", as on `main`, and it names no wall. Three things
help: a smaller drill that is still in the band of the thread; a finer mesh of the
model; or the second model moved, or taken out of the setup, where it stands near
the hole. A message that names the wall is a different change.

**Cuts that still post, as on `main`.** They are the 8,899 of the first table:
- An outline that stands off the axis, or that leans more than 0.05 (2.87
  degrees), and a wall on one side with such a lean (7,320 are off the axis).
- A narrow wall whose corners all stand at D1, within the fit. It reads as the
  wall of the thread, also when a wide shoulder is drawn as narrow strips.
- A shoulder that ends lower than the mouth, also where a first cone that is
  almost vertical raises the mouth. Flat walls under the mouth are #10266.
- A wall 0.3 to 1.0 mm wide that is cut between two columns of the simulation.
- A leaning face or a ridge beside a hole with no lead-in, or with one that opens
  less than the fit. `main` does not read such a face. #10191 and #10333 are about
  leaning metal. The 77,319 of the third table are cuts that `main` posts too.
- The parts beside the source come as one list and are read as one body. A plate
  in that list can raise the mouth of its neighbour.

**Point 3 of the issue is #10338** (`v0.36.0`). When both readings of a program are clean,
the post reports only the wall refinement of the first one. If the refinement of
the second reading could not run, that is not said. This is from reading only.
It is in the post check (`simulate_program`) and not in the rule for the mouth,
and no job is known that shows it.

**Saved files.** The stamp of a paired drill has a new salt. A drill that was
saved before this change is Stale, and is read again.

**Dropped.**
- To read each facet by itself, with a limit of height: it frees a shoulder on
  one side.
- The floor by its height and its lean, with only the height made stricter (the line
  in the review): a face that starts at the foot and turns back stays free.
- The highest mouth of all bodies: a plate with a higher hole hides a shoulder.
- To free each lead-in with no regard to other walls: see the 2 jobs above.
- To make the check stricter for the walls that `main` does not read: that is a
  different change, and it would refuse more right jobs.

**Cost to change.** Low: the lead-in is one file in the sim crate
(`tap_mouth.rs`), and the split into bodies is one file in the app
(`tap_metal.rs`). No file format changes.
