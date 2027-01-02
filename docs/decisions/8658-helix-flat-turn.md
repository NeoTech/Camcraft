## #8658 - 2D Contour beside a "Do not touch" item: each extra pass of a helix ends on a flat turn of its orbit

**What was decided.** Where #8529 cuts a ring's start, or the bore side's
helix, one stepdown at a time at a new place, each such pass with a helix
now flies its orbit one more time, flat on the pass's plane and in the
helix's own sense. The flat turn goes in right where the helix lands, while
the tool is still on the orbit at the plane; what the pass posted after the
landing (its link to the lead-in, its leads and ring) follows as it was.
The builder's `splice_after` puts the two arcs there. The helix of the level
after the pass then goes down over a flat floor.

**Put in once, on the whole path (#8807).** `step_down` only records where
the helix of each extra pass lands. When the last level is posted,
`fly_flat` lays the turns into the finished path. So no plan of a level
reads a turn, and the path is main's path move for move, and the turns. A
turn is left out, and main's helix stands there, in three cases:
- **It would cross another feed.** Two flat feeds at one Z are a pair law
  (a) can read as crossing; the sloped helix of main only grazed the plane,
  so it made no such pair, and `Warning::Crossing` holds the post. The feeds
  are the pass's own link to its lead-in, a lead or ring of another level at
  that plane, and the feeds of a later level's extra passes, which come back
  to the planes of the ones before. `crossed_pairs` reads the whole path. The
  verifier only takes touches at a joint out of that law, so it reports no
  pair more.
- **It would cut deeper than one stepdown.** Where the turn of one pass is
  left out, the slope of its helix stands. A turn of the next pass on that
  orbit would go through it. `stock_planes`, the stock proof of the extra
  passes, reads the path up to the landing; it takes a sloped cut at its
  higher end.
- **It would go where the tool does not go on main's path.** A turn is flat,
  and the sloped helix over it was higher, by up to its drop. So a turn could
  hit a thing that main's path clears. The planner knows only the picked "Do
  not touch" items. It does not know a clamp that is not picked, a body with no
  role, a boss of the part, or what stands at copy 2 of a pattern folder. And
  a clamp can be moved after Generate: it is no part of the stamp, and the
  post reads it live. So no list of solids is enough. A turn stays only where
  main's path flies the same orbit all round over the plane (the helix that
  lands there) and all round at the plane or under it, just after or later
  (`flown_again`). The tool stands upright, so in the turn it goes only where
  it also goes on these two flights. For that no band of the tool may be
  shorter than the way between the two where a narrower band is over it, such
  as flutes over a thin shank (`Cutter::least_run`); an undercut head gets no
  turn. The stock at the end is then main's too. This reason gives no note,
  because main has none and the path is main's there.

**Each job with a turn runs twice (`flat_turn_choice`).** It runs once with the
turns and once without them. The turns stay only if the path with them is the
path without them with the turns put in, move for move, in the same order, with
the same feeds and with nothing else different, and if it has no refusal,
finding or note that the other run does not have. Else the answer is the path
without turns. This is round the whole of `run_job`, after each step that reads
the path.

The reason is that a path with turns can be answered by what reads it. The
shank and the holder are judged against the stock of an earlier time. And
`contour_keep::clear_of_cuts` (#10214) reads the feeds of the chains that are
cut before, turns and all: in a window with an island, a turn of the window made
a crossing that the path without turns does not have, and the island was planned
a second time, with other leads and links, with no finding. In 34,474 such jobs
at the planner 10 of 822 jobs with a turn had another path than that, and in the
application 7 of them posted it. There the only sign was a note that a lead was
shrunk, which the first form of this rule did not count: it counted only a
finding, a note that names a move, and a note of a refused turn. To list the
readers that can do this, and to compare only then, was not taken: a later step that reads the path would be missed
in silence.

The price is time: Generate of a job where a plan made a turn takes about two
times as long (release build, median of 10 runs each: 1.95 times on jobs with one
contour, 1.9 times on a window with an island, against main). A job with no turn
runs once.

The job gives its plans an object beside the items (`FlatTurns`). It says that
a run has no turns, and a plan that makes a turn marks it. The closed chains of
a sketch are planned on more than one thread (#6729), and a state of the
thread did not reach them. `contour_avoid` with the items alone has the turns
and marks nothing: a new caller in a job must hand over `FlatTurns::beside`, and
the compiler does not ask for it.

The version before this one checked each turn when its pass was posted,
against the moves so far, and had no depth check. On random pockets (turned,
rounded and L-shaped, one or two boxes) it cut up to 6.45 mm where main cuts
5 mm, and later levels crossed its turns. The probes before had read only
an upright square, and no crossing by a later level occurred there. Where a
turn stays out, the next level cuts what main cuts there (#8924).

**Why.** A helix lands on its plane with no flat turn. The floor under its
orbit thus slopes up toward the plane above it: half a turn from the
landing point it is half the helix's drop higher. A normal lower level flies
the same helix one stepdown lower, so it cuts one stepdown at each point. But
the next level's helix can cross an earlier band's orbit from the plunge
height. Then `start_plane::lifted_or_fed` feeds it straight down to the plane
of the pass first, and the helix starts there with a flatter turn. It then
cut 4.80 mm with a 4 mm stepdown at plunge height 1 (5.71 mm at plunge
height 3). On a flat floor the same flatter helix cuts one stepdown.

**Dropped.** To keep each turn that keeps the clearance, or that comes no nearer
to a picked item than main does: it hit clamps that the planner does not know
(35 of 693 jobs made for that lost their program). To judge the turns only
after the planner, against all that the app knows: a clamp that is moved later,
and one at a copy, are read only at the post. The rule above keeps as many
paths at one stepdown as the gap to the items did.
A flat turn that leaves the orbit where its link to the
lead-in heads out of the circle (the link-only crossings, under half of
them): it posts a new link the "Do not touch" room checks never read. The
same pitch for the stand-in's helix (the drop of the lifted
helix from the plane of the pass): a helix cannot close on its start in less
than one turn, and `contour_bore.rs` is at the 400-line limit. A flat turn
in the stand-in of `start_plane`: that code is shared by every arm and
knows no orbit, and an opened level of a normal path does not need it. A
refusal: the part can be cut safely. A flat turn at the end of the pass,
with a flight back over the orbit (the first version of #8807): when the
pass had gone on to the lead-in, the tool crossed the "Do not touch" item
two more times than before (#8807's review, 174 probe paths).

**Also in the extra passes of #8835.** A Ramp or Plunge entry with a Helix
transition into a new column beside the item is cut one stepdown at a time
since #8835. Those extra passes go through `step_down` too, so each of them
now ends on the flat turn as well, with the same checks.

**Not changed here.** The stand-in's flatter helix after a normal level
with no extra pass (no case found in this issue's input).

**Saved projects.** The scoped salt `stamp_8658` takes a 2D Contour with a
"Do not touch" item whose rings can be entered by a helix on the bore side
(a Helix entry or a Helix transition, a side that is not Outside or a chain
row set to Inside). A cache of such a path made before this fix reads Stale
once. Each other operation keeps its stamp.

**Cost to change later.** Low. The flat turn is `fly_flat` in
`contour_avoid_flat_turn.rs`, and only `contour_avoid::finish_avoid_contour`
calls it. `PathBuilder::splice_after` (`crates/cl/src/cl/path_splice.rs`)
refuses where a cycle reads a later move, where a compensated span runs over
move `i` and past it, where the last cycle spans move `i` itself, or where
`more` pushes a cycle or a compensated span. A compensated span wholly after
move `i` moves on with its moves.
