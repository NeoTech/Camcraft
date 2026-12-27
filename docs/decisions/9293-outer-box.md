## #9293 - A declared model that is not surely closed is read as its solid outer box

**Decided.** One rule reads a declared stock over a carried one:

- **Not surely closed: the solid outer box** of the whole model. The note on the path
  says so, and so does the hold of a block that a middle setup declares.
- **Surely closed: body by body.** Each body is material between the surfaces that go
  in and out of it.

"Surely closed" is the test of #9252 and #9200 (`pick::winding::closed_bodies`): the gaps
up to 0.001 mm are closed first, and then each body must be closed, with all its facets
outward or all inward. The coordinator confirmed the rule (`coor` seq 199406).

This rule replaces the walls of #9286, the shells of #9245, and the first wall and the
two-sided sheets of the first two commits of #9315. The decision files of #9245 and #9286
tell the history; the modules `declared_shells` and `declared_walls` are gone.

**Why.** A mesh with a missing face, or with a face and its copy, does not tell where its
material is. #9245, #9286 and #9293 each added a count for one more form. Each review then
found a new form that read as air, on the unsafe side: two two-sided boxes with one corner
edge in common, a copy that is cut along the other diagonals, a two-sided box at the edge
of a closed one, a third body over the wall that goes out. The outer box holds each form,
also those that nobody listed.

**The box is that of the whole model**, not of the bad body. A missing face can lie in
another body.

**Stored paths.** The stamp has a new word where a setup declares a model
(`stamp_9073`, `declared-gaps-9293`). A path that was stored over such a model, with this
rule or the rule of #9277 not yet in force, reads out of date one time and does not post
until it is generated again. A declared box or bar keeps its stamp. The stamp does not ask
if the model is closed: a path over a closed model is generated again too.

**Pattern folders** (#9212). Each body is moved to each copy, as the whole declared stock is.
The low hop at a copy reads a stock by the same rule. Where a declared model is read for the
copies only, the path has the word `declared-copies-9293`.

**What stays.**

- The same mesh as the carried stock, facet by facet, has no gap, closed or not.
- Over a convex carried stock, a closed model is read from its highest to its lowest
  surface in each column, as on `main`.
- No column of a closed model reads less than the one list of all its surfaces does.

**The cost in clear jobs.**

- 78 of the 79 model files of the repository that import are surely closed, also as
  `f32`, with 4 decimals and with 3 decimals. The one that is not, `sheet_inner_gap.step`,
  is a sheet with no volume. 17 files do not import on their own and are not in the count.
- A model with a true hole in its mesh, or with one body two times, is refused where the
  holder is in a real hollow of it. The user repairs the model or declares a box.
- Two correct jobs come back: closed bodies that share whole faces (the five boxes of
  #9308), and a bore in a file with 3 decimals.

**The cost in time.** The closed test of a model of 482,400 facets takes 4.5 s in a debug
build, the first time. A release build was not measured.

**Known limits.**

- Models of users were not measured.
- Closed boxes that share an edge can read as "not closed", and the model is then its outer
  box. A probe of a different agent with 10,995 clear jobs on closed models refused 1.1 % of
  them, and 0.3 % before this change. It is the safe side. The way round: join the boxes to
  one closed body.
- A mesh with more than 20,000 edges that have no partner is not repaired. It reads as its
  outer box: the safe side.
- A sealed hollow in a closed model, and air between closed bodies of which one is inside
  out, can read as solid. It is the safe side.
- The outer box is square to the setup that reads it. For a model that is turned, it is
  larger than the box of the model file: the safe side.
- **Unsafe side, not new:** the carried stock is read as before. A carried model that is
  not closed can show material that is not there, and a gap in it is then missed.

**Dropped.**

- The outer box of the bad body alone. The material can go on into another body.
- A repair of the count of two-sided sheets at an edge. It closed one form of four, and it
  read more air as solid.
- To refuse such a model when the stock is set. A bad facet far from the cut would stop
  the job.
- To leave out the one list for a closed model. It would give back a few clear jobs with a
  body that is inside out, and a column could then read less than on `main`.

**Cost to change later.** Low: one test in the app, and one choice at the start of
`DeclaredGaps::of`.
