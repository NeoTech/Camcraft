## #8664 - 2D Contour beside a "Do not touch" item: the arcs that the wall has without the item come back in the finished path

**What was decided.** Since #8600 a 2D Contour piece keeps each fitted arc that
is clear of the keep-out of a "Do not touch" item, and an arc that touches it
runs through its points. Now, when the path is complete, new arcs replace runs of
those short lines where the wall is an arc without the item.

**Why.** A piece that is cut by an item starts and ends at the keep-out. Its
first and its last arc thus often touch it, and they are long: on the input of
the issue (a 60 mm plate with a bowed wall of R40, an item on the bowed wall)
the bowed wall is one arc on each side of the item. Before this fix, since #8600,
that was 78 lines on each level (153 lines before #8600). With the fix each level
posts 3 to 5 lines and 2 arcs on that wall.

**The rule (#8738).** The path is made complete first, as before this change:
the walk of #8600 with its arcs, blends, leads, links and tabs. Only then new
arcs replace runs of lines. Each move of the result is a move of the finished
path, unchanged, or a new arc from one vertex of that path to another over a run
of its flat lines. A lead, a link, a blend, a tab, a rapid and each arc of the
path never change. The rule is also a check on the result (`holds`): if the
result breaks it, or the full-tool verifier refuses one of the new arcs, the
operation keeps the path without new arcs.

**Which arc.** Only an arc that the contour has at the same place without the
items, on the same level (`RingArcs`). Where the path without the items has lines,
the path beside the item has lines. The new arc is the part of that arc between
two vertices on its circle. Where such a part covers fewer lines, the contour's
own fit on these lines is used. Both must keep the limits at the wall.

**The wall: the limits.** An arc is not at the same place as its chords, so beside
an item the wall changes a little. The two sides of a wall are not the same:

- **Into the wall: at most 0.0005 mm deeper than the lines that the arc replaces**
  (`DEEPER`), and never more than the tolerance. That is half of the last digit that
  a post in mm writes. It does not follow the tolerance, because the gouge check of
  the app does not follow it: that check permits 0.01 mm. An earlier head of #8738
  permitted what the path without the item has there, up to the tolerance. In a round
  hole of 64 facets, at the tolerance 0.05 mm, the new arcs went 0.018 mm past the
  facets, and the app refused a program that `main` posts. So in a hole with coarse
  facets the lines stay. The deepest new arc that was measured is 0.000487 mm deeper.
- **Stock left: no more than the arc of the path without the item leaves on the same
  lines**, and never more than the tolerance off them. "No more" has a slack of a
  hundredth part of the tolerance, at most 0.0001 mm, a tenth of the last digit of a
  post. Without the slack the bowed wall of the issue goes back to 78 lines on each
  level, for a difference of 0.00002 mm. None of the jobs below leaves more
  than both paths of `main` by over 0.000095 mm.
- **In a corner of the wall: no more than the tolerance, or no more than the lines leave
  there** (`contour_new_arc_corners.rs`). A round tool leaves stock in a corner on lines
  too, and more of it with Blend. So an arc in the tolerance off its lines can leave
  more than the tolerance on the wall: 0.0118 mm for 0.0097 mm at the tolerance
  0.005 mm. This limit gives back 3 of the 4,603 new arcs of the jobs below, in 2 jobs.
  With it the new path is within the tolerance wherever `main` is.
- With only 0.000001 mm into the wall, for rounding, the issue's wall has 78 lines on
  each level again (its facets are 0.00033 to 0.00043 mm deep). 0.001 mm is a whole
  digit, so a program can say it. Half a digit gives the issue its arcs and stays
  under that.
- Round a corner of the wall, the last whole line at an item stays a line. The
  center of such an arc is at the corner or near it, so all of the arc is about as
  far from the wall beside the corner. There a line, which cuts nearer to the wall
  than an arc, counts also past its end. An arc in its place left up to 0.0007 mm
  more stock there (0.0849 mm for 0.0841 mm at the tolerance 0.05 mm), in 3 of the
  jobs below. An arc goes round a corner if its radius is under 1.25 times the
  distance from the center of the tool to the wall.
- The most over the same lines counts, not each single point: "the same piece of
  the wall" is the wall along these lines. At one point of a wall a new arc was up
  to 0.36 of the tolerance worse than both of the other paths.
- The largest cut past the wall and the most stock left on it, both in parts of the
  tolerance. These are the 80, 20 and 23 jobs with new arcs of 800 jobs with a clamp
  and a pin near a corner (the wall is the polygon that the contour reads):

  | Tolerance | With the item, before | Without the item | With the item, now |
  |---|---|---|---|
  | 0.001 mm | 0.23 / 2.98 | 0.45 / 382 | 0.32 / 2.98 |
  | 0.01 mm | 0.26 / 0.01 | 0.21 / 30.9 | 0.21 / 0.83 |
  | 0.1 mm | 0.05 / 0.00 | 0.02 / 1.30 | 0.05 / 0.98 |

  (Without the item, 382 and 30.9 are the stock beside a corner with a larger
  blend. Beside the item that blend is smaller, before and now.)

**The laws of the app have the last word** (`new_arc_choice.rs`). The planner cannot
know each law that reads its path. The gouge check permits 0.01 mm less the known
error of a coarse mesh, so on a mesh with 0.0097 mm of such an error an arc that is
0.0004 mm deep is a gouge, and the lines are none. So:

- The arcs go into the path after all steps that plan (`NewArcs::given`). The app
  reads the stock along a path and plans again with it, and an arc is read a little
  wider than its lines. The plan is thus always the plan with the lines.
- Where the job with new arcs is refused, or has a finding or a note on a move, the
  job runs once more without them. The arcs stay only where that run says the same of
  the same moves. Else its answer is the answer, a refusal too. So the new arcs can
  take away no program that `main` posts.
- Each run of the job has its own `NewArcs`, and hands it to the planner with the items
  (`Beside`). It is an argument and not a state of the thread, because the closed
  chains of a sketch are planned on more than one thread (#6729). With a state of the
  thread such a chain got its arcs at once, also in a job that asked for none, and the
  program depended on the number of threads. A cut gets its arcs only where each plan
  with the same lines says the same arcs, so the order of the plans does not count, and
  the first plan of a chain gives nothing to its second one.
  `contour_avoid` with the items alone gives the arcs at once: a new caller in a job
  must hand over `NewArcs::beside`, and the compiler does not ask for it.
- A path with nothing to say is not made again, so a normal job costs no more time. A
  job with new arcs that is refused, or that has a finding or a note on a move, is made
  twice and takes about twice the time (5.4 s for 2.7 s). A cancelled job stays
  cancelled, in the second run too.

**Only where the arcs reach the machine as arcs** (`stamp_8738.rs`, `chorded`). Two
readers after the choice above make chords of each arc. The chords do not end at the
points of the wall, and they stand up to 0.01 mm inside the arc, also where the
tolerance of the operation is smaller:

- a tilted plane has no G2/G3, so `TiltedFrame::world_path` posts the arcs as chords;
- a post script can state `linearizeArcs`. No script for a mill that we ship does.

Beside a rounded corner in a side plane the chords of a new arc were 0.0096 mm in the
wall, at a point that `main` clears by 0.0004 mm. So in a tilted plane, and under a
script that names `linearizeArcs`, the job has no new arcs: its path is the one of
`main`, move for move. The name is enough, because a script may set it in `onOpen`
from an option that only the post knows. A plane that stands upright (A 0 B 0) keeps
its arcs. 64 jobs in tilted planes, half of them in a pattern folder, are the same as on
`main`; without this rule 25 of them are not.

Not covered: a script that is given only at the time of the post, in the place of the
script of the setup, and a script that makes lines of the arcs in its own code. With
`linearizeArcs` and `chordTolerance = 0.05`, given only to the post, a new arc went up
to 0.0469 mm deeper into the wall than the program of `main` from the same script. The
`chordTolerance` that the script states is the bound, and the arcs of `main` have the
same error in such a program.

**Never nearer to an item, in 3D.** Each new arc is read with the full-tool
verifier (`AvoidSpec::hits_named`) against every item of the operation, on each
level. It may come no nearer to any item than the lines of the cut that it is in
(the lines of one height and one feed that follow each other). An arc that does
is split: the lines near the item stay lines. All other moves are the moves of
the path before, so the whole path comes no nearer to any item than before. That
follows from the rule, and it was measured too (below).

An item counts also where it has no keep-out: with its top just under the level,
or just over the holder. (An earlier head of #8738 tested only the items with a
keep-out at the level. A bolt head 1.65 mm under the level came 0.0022 mm nearer.)
A facet is left out of the reading only by a proved bound: the part of the tool on
the cut and the facet are apart by more than the gap that is asked for, along one
direction (`Items::apart`).

**Measured** against `main` `987cc98bce`, on random jobs (each shape, side,
direction, tab, blend, lead, link and tool of the contour; upright, leaned and
round items; items with the top just under a level and items just over the
holder), 23,000 jobs, 16,569 of them with a path, 1,501 of these with new arcs:

- moves that break the rule 0, items nearer to the tool 0 (over the whole path, and
  over each cut), changed verdicts and notes 0. What counts is the nearest part of the
  tool: it comes no nearer than on `main`, to the 0.000001 mm to which a gap is read.
  A part that is not the nearest can come nearer. The most that was seen is a
  shank at 5.3822 mm from the item for 5.3965 mm, 0.0142 mm less, where the cutter is
  the nearest part and has the same gap as before;
- flat lines in the changed paths 207,115 before and 78,580 after, with 4,320 new
  arcs;
- 3,000 more jobs at coarse round walls (24 to 120 facets, tolerance 0.002 to 0.1 mm,
  both directions of the cut): changed verdicts 0, items nearer 0, and no new arc is
  deeper into the wall than its lines. 84 of 1,310 bosses have new arcs, and only 2 of
  1,690 holes, because an arc in a coarse hole goes past the facets;
- the check on the result refused 0 results. So it is a guard and not a normal
  way: a new arc is already tested against each item before it is used. Two unit
  tests hold the guard (`the_path_stays_when_the_result_breaks_the_rule` and
  `the_path_stays_when_the_verifier_refuses_the_result`).

**This changes one part of the decision of #8600.** Its list of dropped options
has "to fit the arcs again on each side of the item: a new fit can join points
in a different way, and gives no more than to keep the arcs that are clear". On
a bowed wall it gives more: the arc that touches is most of the wall. The first
reason is met by the rule above. The rest of #8600 stays, also its rule for saved
paths (last paragraph).

**Cost.** The least gap of a cut is read only where the wall has an arc over its
lines. The gap is a bisection on the verifier's clearance, to 0.000001 mm. The
verifier is slow, so it is asked only for the facets that can be nearer than the
least gap so far, one by one, the nearest one first. Time on one core (release
build, before and after this change):
a bowed plate with 4 clamps of 96 facets 0.34 s and 0.39 s, with 6 sloped clamps
of 100 facets 0.47 s both; a plate with 6 to 8 clamps and no new arc the same. With
24 items of 800 to 1,596 facets and 10 levels it is 35 to 65 s before and 38 to
69 s after, and at the most 1.25 times the time before (a round part, sloped items:
41 s and 52 s).

**Dropped.**

- To fit the arcs before the blends, in the walk of #8600 (the earlier heads of
  #8738). The radius of a blend follows the length of the two moves at the corner,
  so a long new arc beside a corner changed the blend: 0.107 mm more stock in the
  corner.
- A new fit on the points without a look at the path without the items. It gives
  a little more (an arc through all points of a wall), but it can stand 0.018 mm
  off lines that both paths have at the tolerance 0.02 mm.
- To take an arc of the ring from another level. Two levels can start at
  different points of the ring, so one has an arc where the other has lines: an
  arc left 0.0113 mm of stock where both paths leave none.
- To let a new arc stand off its lines by 1.5 times the tolerance, as the
  contour's own fit does where the points are off the circle.
- To test the gap in the plane, against the keep-out of each item. The keep-out
  of a sloped item reaches further out than the item, and an item has none where
  the tool passes over or under it.
- To sample an arc for its gap: a sample can miss the nearest point.

**Saved paths.** No stamp salt, as #8600 decided for the same arcs (#8889): the
old path is in tolerance and clear of the item, and only longer. A saved 2D
Contour beside an item keeps its short lines until the user generates it again.
Only under a script that names `linearizeArcs` the stamp has a word more. So a path
with new arcs reads Stale when its setup gets such a script, and also when it loses it.

**Cost to change later.** Low. The rule is in `contour_avoid_arcs.rs` and
`contour_avoid_gap3.rs`. `finish_avoid_contour` calls it once, as its last step.
`prepare_band` gives the corners of the wall. In the app, `contour_new_arcs.rs` holds
the arcs until the plan is complete, and `new_arc_choice.rs` is one call in `run_job`.
A pocket has a choice of its own for its arcs (#9241), inside the run of each member.
The two never act on the same operation. `AvoidSink` carries the arcs of the rings,
and `contour_avoid_emit.rs` and `contour_avoid_piece.rs` read them before an item cuts
a ring.

## A law read on the plan must hold with the new arcs too (#8738)

**Decided.** The app plans with the lines and gets the arcs later. So each law that
the app reads on a plan, and that an arc can fail, is read with the arcs too, or is
read again after them. Where only the arcs fail, the job leaves them out of that cut
(`Beside::leave_out`) and the cut keeps its lines.

- **The wall of a sided open chain** (`contour_sketch_open::check_closed_path`), for
  one chain and for chains cut as one region. Before, a DXF sketch with a 64-facet
  circle beside a "Do not touch" item and an open line 2.995 mm from the tool on the
  lines posted an arc 2.974 mm from that line, for an allowance of 2.990 mm. The
  verifier has no body for a drawn line, so nothing after the plan saw it.
- **The other closed walls of the drawing** (`contour_keep::with_clear_arcs`): the
  same rule, in the generator.
- **The walls of the neighbours** are #10214's (docs/decisions/10214-entry-clear-of-islands.md):
  a new wall check on a sketch cut needs the same two readings.
- **The count of the cuts of the closed loops**, which the tab lift reads (#9462), is
  made again with the arcs (`tab_stock::given`). The count of the lines reached into
  the open runs after the loops, and lifted their rapids.
- **A call with the items alone** (`closed_contour_clear` with no job) runs as a job of
  its own, so the walls are read on the lines first. Before, it refused a wall that
  the lines clear. `clear_of_cuts` called this way keeps the path where a second plan
  with arcs enters a wall; the app always gives a job.

**Why no repair of the gap filter.** `keeps` and `reaches` (`contour_avoid_gap3.rs`) can
skip a facet that the verifier hits by up to 0.0023 mm with its arc margin. The arc is
not nearer to the item than the gap there, and `passes` asks the verifier about all
items, so the cost is the lines of that path and no cut.

**Cost.** Where the arcs of one cut fail a wall, all arcs of that chain's path stay
out, also far from the wall.
