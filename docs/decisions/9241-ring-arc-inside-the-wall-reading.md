## #9241 - A 2D ring arc that bows past the verifier's reading of the wall posts as lines

**Decided.** The sided arc fit of the 2D rings (`arc_side::ring_fit`: 2D Pocket
Offset rings, Waterline and Auto, 2D Offset, and the rings fallback of 2D
Adaptive, on the old planner) reads each arc that it fits by how far the arc
bows off its chords toward the wall. An arc that bows more than the budget
posts as the lines of its own vertices: the points that the plan proved. The
rule is in `machining2d/arc_wall_bow.rs`:

- The bow of an arc on a chord is how far it stands off the chord, read at
  the larger of the arc's two end radii. It counts where the chord has the
  area on the side of the arc's centre (a hollow of the wall): there the arc
  bows toward the wall.
- A chord can itself stand inside the true offset: the area's offset chords
  its round joins at 0.005 mm. A chord is read as a join chord where the walk
  turns toward the wall at one of its ends (or an end has no neighbour) and
  its sagitta on the circle of the tool radius plus the leave is at most
  **0.006 mm**; that sagitta is added to the bow. A longer chord is an edge.
- The budget for the sum is **0.007 mm**. The verifier's gouge allowance is
  0.010 mm. Its solid law sweeps an arc as chords with a sagitta of 0.002 mm
  and widens them by that much, and 0.001 mm is kept for the rounding of a
  posted arc centre (three decimals in mm). 0.010 - 0.002 - 0.001 = 0.007.
- The lines must not be past the wall at a point by more than the arc that
  they replace, so an arc can go back to lines in part. A chord between two
  vertices on the arc's circle or inside it lies inside the circle: its line
  is nowhere nearer the wall than the arc. A chord with a vertex past the
  circle is nearer beside that vertex. So **the two chords at every vertex
  past the circle stay a piece of the arc of `main`**, on to the next vertex
  on the circle each way. The other chords go back to lines.
- "Past the circle" and "on the circle" are read to **1e-6 mm**. That is the
  lattice on which path and mesh coordinates, and the arc centres of a path
  that is not posted yet, stand. Each radius is read as
  the path has it: from the centre on that lattice, to the vertex as it is.
  The control and the verifier read an arc at the larger of its two end radii,
  so a piece of the arc can stand up to 1e-6 mm farther out than the arc of
  `main`. The rule says nothing under that.
- Some arcs stay whole and keep the decision of `main`: where a chord over
  the budget is in such a piece (lines would not take its bow away); where
  the arc stands off a chord that has the area on the other side than its
  centre (round a boss the arc stands off its chords away from the wall);
  where one of its chords lies past its circle; where a vertex stands as far
  past its circle (from the smaller end radius) as the arc bows past the
  chord that is over the budget. The last two come from the first form of
  the rule and are on the safe side.
- The arc note counts an arc that went back to lines once, in part or as a
  whole; its pieces that stay arcs are no fitted arcs of their own.
- **A path with an arc put back to lines is `main` in every other move, or it
  is the path of `main`** (`ring_arc_main.rs`). Laws that run after the fit
  read the walk, and with lines in it they can decide in another way: the
  crossing law, the corner law of blended turns, a link. So such a path is
  made a second time with the fit of `main`, and the two are compared move by
  move. Each move must be the next move of `main`, equal in all it has (kind,
  ends, centre, hand, feed), or one of a chain that stands for the next arc
  of `main`. A chain is made of lines that the fit put in the place of that
  arc and of pieces of the arc between them. It runs from the start of the
  arc, as the corners on each side left it, to its end, each move farther
  along the arc than the one before. This test has no tolerance along the
  arc. Rapids and plunges are read as feeds are: where an entry does not fit,
  the plunge that stands in for it goes down at a vertex of the walk, and
  with lines that can be another vertex (`wf100404-0` of our own check, not
  deeper). The notes must be the ones of `main` too, but for the arc note:
  it counts the arcs that the fit gave up, which is what this change changes.
  With any other difference the path of `main` is posted, also where one of
  the two runs is refused. Where the two paths have the same moves, the arc
  note can still count an arc more than on `main` (1 of 1,495 jobs).
- **The same choice is made again after each step that reads the finished
  path** (`ring_arc_twin.rs`). The start and exit points of a 2D Offset are
  looked for on that path, and an entry there ends in an arc: a plunge, a line
  or none, and the arc on to the ring. Our own check of head `03e092d235` found
  a job (Outside, Helix entry, the start point on a wall vertex) where that arc
  was the first ring arc of `main`. With lines in its place the start point was
  refused, and `main` posts the job. Such a step now gets both paths
  (`ring_arc_twin::then`), and the test above is made on what it gives.
- **The last choice is round the whole job** (`ring_arc_choice.rs` in the app).
  The laws that come later (depth, part, fixtures, "Do not touch", carried
  stock, entries, links) read the path as well. Where a path with such lines is
  refused, or has a finding that is more than one of the planner's own notes
  said again, or a note that names a move, the job runs once more with the arcs
  of `main`. The path with lines stays only where `main` has each of its
  findings, in the same words and at the same move, and each of its notes. In
  every other case the answer is the one of `main`, a refusal too. A cancelled
  job stays cancelled. A path with nothing to say costs no second run.
- **Where the arcs do not reach the machine as arcs, the job is made with the
  arcs of `main`** (`stamp_9241::chorded`, read when the job is collected). A
  tilted plane (3+2) has no G2/G3: `TiltedFrame::world_path` turns each arc
  into chords of 0.01 mm, after all the steps above. A post script with
  `linearizeArcs = true` does the same in the program. The chords of a line or
  of a piece of an arc end at other points than those of the whole arc, and
  between them the cutter came nearer to the wall than on `main`. Our own check
  of head `ccb0e731e5` found it: by up to 0.0050 mm in 13 of 60 tilted jobs, and
  by up to 0.0040 mm in 1 of the 13 jobs that posted on both sides through a
  copy of the LinuxCNC script with that word (83 jobs run; 68 are refused on
  both, because the post cannot hold its chord tolerance). With the arcs read as
  chords of 0.01 mm, without a post, it was up to 0.0061 mm in 133 of 526 jobs.
  No tilted job had gained a post from the lines. A plane that stands
  upright (A 0, B 0) keeps its arcs, and so the lines too. In a script the name
  `linearizeArcs` is enough: a script can set it in `onOpen` from an option of
  the post. No script for a mill that we ship has it.
- **The levels are planned again from the path of `main`.** After another
  operation the stock is read in a box round the path, and the box of an arc is
  the one of its full circle. With lines the box is smaller, and the level in
  the air at Top was left out in a job that `main` cuts with it
  (`LevelStock::reread` reads `ring_arc_twin::main_of` now).
- What a later operation reads is the posted path itself: the stock that this
  one leaves (rest from previous operations, the level stock of an operation
  after it) and the gates of the whole program, such as the one that reads the
  path against stock beside a clipped block (#9175). Lines leave up to 0.01 mm
  more at a wall point than the arc did ("Not covered").
- This is a check on the result, so it does not need a list of causes. Three
  are known. The crossing law kept an arc that `main` gives up (0.0049 mm
  deeper than `main` at a wall point, job `34142-0`, held on both sides). A
  corner stayed sharp that `main` rounds (0.0010 mm, `30306-0`, held on both
  sides). A corner turned on a smaller arc than on `main`: an arc beside it
  was back to lines, so its leg was short, and the arcs at that corner then
  ran on farther into it. In a pocket of 35 wall vertices (6 mm tool,
  Waterline, blended turns, posted on both sides) one of them was 0.0038 mm
  past the wall at a point that `main` clears by 0.04 mm. Our own check of
  head `c48847f5e0` found that case. The rule there compared the tallies of
  the corners, and the two tallies were equal.
- The second path costs a second run of the emitter for a path with an arc
  put back, and for no other. What the keep-out emitter plans at a level
  before its ring fit (the keep-out region and the passes) does not depend on
  the fit, so the second run takes it from the first (`Kept`). Without that a
  changed job with "Do not touch" picks took about 40 % more processor time.
  The choice round the whole job runs all of it twice where a path with lines
  has a finding. The processor time of the generation is 1.41 times the one of
  `main` over 1,495 jobs of our sets: 1.01 times where the path is main's, 1.13
  times for lines without a finding, 1.56 times with one, and about 2.5 times in
  the worst job. These sets are made to have such arcs.
- The rule compares the lines with the arc of `main` only. It does not say
  that a path is clear of the wall: `main` itself has lines and arcs past
  the wall, and `verify` rules on them as before. What was measured, with
  the measure and its threshold, is in the pull request of this change
  (#9276, "Comparison with main").
- The side of the area is read chord by chord. The fit reads it on the first
  chord of a run that has one, and a run can have chords with the area on
  the other side.
- Under a radial stock to leave of **0.02 mm** or more no arc is read: the
  leave holds the bow, and the fit is the one of `main`.

- With blended turns (`blend_turns`) the corners of the walk are rounded
  after the fit. A vertex of an arc that went back to lines is judged as the
  fit had it (`ring_fit_held` names each; `fillet_corners_except` reads
  them). Where the walk as fitted had no corner (a vertex between two lines
  of one such arc, and an end of it where the arc ran on into its neighbour
  by less than the corner angle of the rounding, 0.5 degrees) the vertex
  stays sharp and is not counted as a corner. Where the fit had a corner
  that the fillet law refuses on the fitted pieces, that refusal stands and
  is counted as on `main`. Only a corner that the law rounds on the fitted
  pieces is rounded, on the lines. A corner arc at any other vertex would
  leave stock that the fitted arc did not leave: before this rule was added,
  up to 0.054 mm more than `main` at a wall point.
  A vertex is named by its pass and its index in the pass, not by its
  point: a pass can visit one point twice, and each visit keeps its own
  name (by the point, the second visit took the verdict of the first). The
  seam of a closed walk is never rounded; it is counted as read on the
  lines.
  Since the move by move test this memory is not what keeps a path from being
  deeper. It is what lets a path with lines pass that test: without it the
  corners of most such paths differ from `main` and the path of `main` is
  posted. Of 1,770 random pockets with blended turns and an arc put back,
  1,763 keep their lines with it, and 469 without the refusals that it holds.

The path's arc note counts a held arc with the arcs that "could not be proved
inside the cutter-centre area", in the keep-out emitter too (an operation
with "Do not touch" picks, blended or not). The verifier, its allowance and
the fit tolerance do not change.

A program in which arcs go back to lines has more moves: one line for each
chord of the arc. Where the wall is meshed finely and many arcs are held, the
program can be several times as long (the largest seen: 6.4 times).

**Why.** The sided fit bounds the bow of an arc off its chords at the fit
tolerance, 0.01 mm. That is the whole allowance of the verifier, which then
has no room for its own chord reading. On the part of the issue (a boss whose
round wall is meshed at 0.5 mm chords, 3 mm tool, stock to leave 0) one arc
of each level stands 0.0091 mm past the wall. `verify` reports it as a cut
past the finish surface and the post is held. Each line of the same ring
stands at most 0.005 mm past the wall and is clean. The 3D twin of this
fault is #8881.

The fit does not know the walls. It has the walk and the area. A chord of the
walk is a move that the plan proved, so the bow of the arc off its chords is
what the arc adds, and lines take it away again.

**Considered and dropped.**

- Loosen the verifier, or its allowance. The verifier is right: the arc does
  stand that far past the wall.
- A lower fit tolerance for all rings. It gives fewer and shorter arcs on
  every job, also where the arcs are clean.
- Hold arcs round a boss too (over 0.005 mm), and hold an arc whatever its
  vertices do. A few more of 4200 random jobs posted. But in 4 of the 4200
  the lines stood deeper past the wall than the arc that they replaced (by
  0.000003 to 0.0017 mm; an earlier form of it, in 27 of 2100 jobs). No path
  may be deeper than the one of `main`.
- Compare the arc's largest bow with the farthest vertex only (the rule up
  to head `785601779c`). The two are different spots. In one job of a later
  check (`24032-1`: a wavy round boss, 1 mm tool, 2D Offset) `main` posts an
  arc that is 0.0002 mm past the wall at a spot where the lines were
  0.0020 mm past it: the vertex there is on a join chord, 0.0021 mm past
  the wall. A unit test pins that arc with its numbers.
- Put such an arc back to lines when `verify` would hold the arc anyway (a
  reading over 0.008 mm). It kept every newly posted job of a 249-job sample
  (73 of 73). But the reading is an estimate, and `main` posts arcs that
  stand up to 0.0098 mm past the wall, so "held anyway" is not proved.
- Let a line through a vertex past the circle where no chord of a round
  join is near (the rule of head `e0f6ff2077`). It rested on the argument
  that an edge of the area's own offset follows the wall. It does so only to
  the slope of the wall. The part is cut 1e-6 mm above the level
  (`material_above`), so on a wall that leans away from the tool by `s` mm
  for each mm up the edge stands about `s` x 1e-6 mm past the wall at the
  level, on `main` too. Where the arc of `main` was inside the wall, the line
  was deeper than `main` by that much: 2.2e-6 mm in job `62512-0` (a wavy
  boss, its wall leaning in to 86 % over 1.2 mm), and 7.6e-5 mm on the same
  kind of boss made a flat cone. The amount is small, but it has no bound
  that the rule knows. The rule that was taken posts fewer of the jobs that
  `main` holds: 291 of 472 in our sets.
- Keep the path of `main` where the crossing law acted, or where the two
  paths tally their corners in different ways (the rule of head
  `c48847f5e0`). It missed a corner that both round with another radius, and
  it gave up 85 jobs of our sets that post under the exact rule: there the crossing law
  acts in the same way on both paths.
- Allow 1e-6 mm along the arc in the move by move test. A walk can have a
  double point 1e-6 mm from the end of an arc; its line then goes back along
  the arc by that much. Such a path is the one of `main` (a few of our
  random jobs). A tolerance would make the rule less than exact for them.
- Keep the whole arc where any vertex is past its circle, not only a piece.
  In a sample of 249 jobs it kept 26 of the 73 newly posted jobs. With
  pieces, 52 jobs of that sample post that `main` holds (counted before the
  two reasons above to post the path of `main`).
- Read the bow only, with no join chords, and keep each arc that has any
  vertex past its circle. The part of the issue stays held: its arcs have
  vertices a little past their circles.
- Fit a run again on the side of the most chords. It would change arcs in
  programs that post today; lines are what the plan proved.
- Pass the walls into the fit and measure each arc against them. This is the
  exact proof. It needs the part's section at each level in the emit code of
  three planners, in files that are at the 400-line limit. It is the better
  base for a later change (see below).

**Stamps.** `stamp_9241` adds a salt to the stamp of 2D Pocket (not Zigzag),
2D Offset and 2D Adaptive (not Trochoidal) with a radial stock to leave under
0.02 mm. Those go Stale once after an update. An operation with a leave of
0.02 mm or more, a Zigzag pocket, a Trochoidal adaptive and every other kind
keep their stamp. The scope is wider than the change in two cases, because
the stamp cannot see them: an operation of the new planner (which does not
use this fit), and a 2D Adaptive whose rings fallback is not taken. Such an
operation takes one word more where the script of its setup's post names
`linearizeArcs`: another post, or an edit of the script, then reads Stale.

The salt reaches 7 saved operations in 5 example projects (`first-router-part`,
and the catalog cases `2d/first-part`, `2d/adaptive-pocket`, `2d/qa-q01-plate`
and `multiaxis/indexed`). Each regenerates at this change to the moves that
main generates, so only their stamps are renewed; the saved moves and the
posted programs of the examples do not change.

**Refresh note.** `stamp_modules.rs` gets one line at its end, and `stamp.rs`
one call after the `stamp_9043` call. Other pull requests add lines at the
same places (`stamp_9073` and `stamp_9213` are on `main` since this branch
was cut). In a merge keep each line; each salt has its own scope, so the
order of the new calls among themselves is free, but it is part of the
digest: after the merge it must not change again. `stamp.rs` is over 400
lines on `main`, so the merged file must not be longer than the one of
`main` plus nothing: put the call on the line of an existing comment, as
this change does. This change does not touch the files of #8958 (the 3D
twin).

**Not covered.**

- An arc round a boss, an arc with a chord past its circle, an arc with
  chords on both sides that it stands off, and an arc whose chord over the
  budget has a vertex past its circle keep the decision of `main`. Where
  `verify` holds such an arc, the job is held as before.
- Lines in place of an arc leave up to the fit tolerance (0.01 mm) more
  stock at a wall point than the arc did: the arc stood that far past its
  chords, toward the wall.
- A post script that is given only when the program is posted is not seen at
  the generation. If it states `linearizeArcs`, its chords stay within its own
  `chordTolerance` of the posted path, but they are not those of `main`.
- A wall whose mesh stands off the true model by more than the importer
  promised leaves less than 0.010 mm (`model_excess`); such a job can be held
  as on `main`.

**Follow-up (not filed).** #8958 holds the same kind of arc for the 3D
rings in `machining3d/ring_arc_hold.rs`, with the walls and the verifier
itself. One shared helper for both, with the part's section passed to the 2D
fit, would replace the bound of this change by a measurement and would cover
the arcs that this change leaves to `main`.

Two more, each with its own comparison against `main` (not filed):

- The limit "an arc with a chord that lies past its circle stays" is on the
  safe side and may not be needed: a chord past the circle has both ends
  past it, so it is in a piece that stays. Without it more of the jobs that
  stay held may post. It changes which jobs post, so it is not part of this
  change.
- The leave from which nothing is read (0.02 mm) is wider than needed: a
  budget of 0.007 mm plus the leave would keep arcs that are clear of the
  wall at a small leave.

**Cost to change later.** Low. The rule is one module of the motion crate
with its pins, two arguments of `ring_fit`, and one scoped salt. A change of
a bound moves paths, so it needs a new salt.
