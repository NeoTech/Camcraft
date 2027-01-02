## #8165 - the rotary verify reads the flute against the facets of the part

**What happened.** The flute pass of #7575 reads the flute where a ray of the
field runs (0.25 mm apart). What lies between two rays is silent: a wall up to
one pitch past the budget, the edge of a keyway at the end face (0.1955 mm deep
at a Cusp height of 0.1 mm, and the program posted), a thin flute at any depth,
the corner of a bull nose, a cone.

**What was decided.**

- **One rule for all gaps.** The flute less the budget is one convex body
  (`verify::rotary_body`: a core cylinder grown by the corner's radius less the
  budget; a cone is the second form). Where it touches a facet of the part, the
  flute is more than the budget deep: the `Gouge` that is there already.
- **It only adds.** The ray read and its samples stay and run as an "or" where
  the facets are clear. The field law and `add_flute_hits` do not change.
- **A stretch of the move at a time, no samples** (`verify::rotary_touch`). A
  plane that has the flute on one side at both ends of a stretch, by more than
  the turn can bow a path out (the distance from the tip times θ² / 8), has it
  there all the way. So most facets are cleared for the whole move at once. A
  facet that no plane clears is looked at in the middle of the stretch: a touch
  is a strike, else the stretch is halved with the facets that are left.
- **What can pass.** The halving ends when no point of the flute moves more than
  0.01 mm. Each pose is then within 0.005 mm of one that was looked at, so a cut
  less than 0.005 mm past the budget can pass, and no deeper one. This is so by
  construction; no step leaves moves out that would have to be counted.
- **A flute that touches no facet** is all in the part or all out of it: one
  point, by the parity of three rays, says which.
- **A tool no wider than the budget** has no body. Its axis is walked by the
  distance from the skin.
- **A flute with an outline, a pilot or an undercut** is `EnvelopeUnjudged`,
  never silence. The five rotary kinds take only ball, flat and bull nose, so no
  job of today gets there.
- **An open mesh stays not judged,** station by station, as #7667 decided.
- **Only the flute inside the part's outermost radius is read.** What stands
  farther out meets nothing, and the turn of a long flute would cost halvings.
- **The stamp.** A saved clean verdict can be wrong, so each rotary operation
  reads Stale one time (`stamp_8165`).

**The words of the hold.** For Rotary Contour and Rotary Parallel the post says
the Cusp height in the unit of the document and a way out that was run:

| Way out, on 12 keyway jobs that only this finding holds | Posts |
|---|---|
| a larger Cusp height (2 to 8 times), more than the cut is deep | 12 of 12; the cut stays in the part, and the text says so |
| a Stock to leave of 0.1 mm, Rotary Parallel | 2 of 2; Rotary Contour has no such field |
| a ball of half or three quarters of the diameter | 0 of 12 and 0 of 8; mostly more such cuts |
| a larger ball | some post, some do not |

Only the first two are in the text. Rotary Offset, Flow and Guided get no
advice: no random job of theirs was held by this finding alone. The row in the
Issues card keeps its words.

**Measured against `main`** (a241d4b747), flute pass and post:

| Check | Result |
|---|---|
| 1,372 random jobs over the five kinds, 3,632,128 moves | 0 findings lost; 0 programs held on `main` and posted here |
| the same jobs, new findings | 6,014 moves in 114 jobs; each is past its budget by an own reckoning that shares no code (least: 0.00002 mm) |
| programs that `main` posts there | 759, of them 8 keyways; 1 is newly held, a keyway |
| 120 keyway jobs with a slot just wider than the ball | 0 lost; 1,228 new findings, 0 false |
| 20,000 random moves of ball, flat and bull nose | 13,367 held, 6,633 clear, 0 wrong in either direction |
| time of the flute pass, 1,372 jobs | 83.8 s on `main`, 143.7 s here: 1.7 times; the worst single job 20 times (0.03 s to 0.61 s) |

The generators do cut keyway edges too deep. That is #10543, and this check
does not hide it.

**Limits, stated.**

- A cut less than 0.005 mm past the budget.
- A tool no wider than the budget, side-on: up to its own radius.
- A station where the mesh is open.
- The sweep off the diagonal (a head that arrives before or after the table) and
  the rapids, as before.
- No random job with a flat or a bull nose posts on `main` (all are held for a
  rest that is not measured), so for these the proof is the findings and the
  20,000 moves, not a posted program.

**Considered and dropped.**

- Sub-rays where the part steps: they make the band smaller and do not close it,
  and thin flutes and tips need two more rules.
- Samples with a step that follows the tool's radius (the plan of this issue): 7
  times the time of `main` on small jobs, and the moves between samples had to be
  counted to trust it.
- To hold only what is past the budget by a margin: it would hide real cuts.

**Cost to change later.** Low. Three modules with one caller. A new flute shape
is one more arm of `rotary_body::read`.
