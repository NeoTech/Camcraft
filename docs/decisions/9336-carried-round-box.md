## #9336 - The box over a carried round ends at its rim

**What was decided.** A setup that takes a cut round stock from the setup before
judges its rapids against a box over that stock. The box came from the grid
columns that have material. A column at the rim is air where its centre is
outside the circle, so for 80 and 110 mm the box ended 0.125 mm inside the round
on +X and +Y. The same was true for a stock from a model (80 x 80 mm: 0.125 mm),
and for each stock, a box included, in a setup that is turned by an angle that
is no quarter turn (a round of 80 mm at 30 degrees about Z with 12 mm cutters:
0.25 mm, on all four sides). Now a side of the box where the cuts took back less
than one cell is read at the rim of the uncut stock (`rest::across::round_rim`).
At a sharp corner of a model the columns end more than one cell inside the rim.
So for a model, what the cuts took back is measured from the same grid without
the cuts.
The rim is computed from the stock and the turns, not from the grid: the turned
end circles of a round, the turned vertices of a model, the turned corners of a
box. The top is read in the same way where the stock ends there in an edge or a
point, for example a round that leans.

A lying round that is turned about its own axis has no grid, so its laws read the
uncut block alone. That block came from the mesh and ended up to 0.24 mm inside a
round of 100 mm. The block of a round now holds the true round.

**Why there.** All laws that read the carried stock get this one box: the rapid
law, the R plane law of a drill, the entries and the note of an overhang. One
correct box repairs each of them.

**What was dropped.**

- To count a rim column as material when a part of it is in the circle. That
  changes the grid of each simulation, each rest path and each stock volume.
- To hand the true circle of #9289 to the rapid law of a carried stock. It would
  hold rapids through material that the earlier setup did cut away.
- To make each side of each carried stock one cell wider. A box at quarter turns
  is exact, and a clear rapid beside it would be refused.
- To compare each side with the uncut block, as the first version of this change
  did. The block of a round is the turned box round it, up to 23 mm outside the
  metal at 45 degrees, so the rule did nothing there.

**What it costs.**

- A side that the earlier setup skimmed by less than one cell is read as not cut.
  A rapid in that thin space is refused, on the safe side. A box at quarter turns
  is read as before.
- Between the axes the box stands outside the round, as before. A clear rapid
  there is refused, as before.
- Each stored path that takes a round, a model or a stock at such a turn from an
  earlier setup reads out of date one time. No other path does.
- 'Probe work offset' reads the centre of the same box where no grid of its own
  setup stands, so its point on such a stock moves to the axis (0.06 mm at 80 mm).
- A stock from a model is carried a second time, without its cuts. The cache of
  the carried bodies keeps that one too.

**To change it later.** Remove `round_rim` and its three calls and one salt in
`rest/across.rs`.
