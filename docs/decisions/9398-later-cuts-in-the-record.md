## #9398 - The cuts after an angled turn come into the record of a carried model

**What was decided.** The box over a carried stock from a model asks the exact record of the
cuts what still stands (#9373). A turn that is no quarter turn drops that record, so the body
before the turn was asked, without the cuts of the later setups. A boss that a turned Setup2
cut away still counted as stock in Setup3, and a clear low rapid was refused. Now each later
cut is turned back into the frame of the record and made there (`rest/later_cuts.rs`).

**A second cause.** After an angled turn the grid columns stand up to two cells past a wall at
its old height, so that no law reads too little stock (#9351). Setup2 cut the boss away with
1 mm of room, and some of those columns stayed at the raw top. So the box stayed there too,
whatever the record said. Now the top of the box starts at the top of the record. The uncut
facets that still stand put it up again, as in #9373. It is used only when the record then
proves, over the whole stock, that nothing stands over it. If not, the box is as before.

**Why this is safe.** The turn is rigid, so the cut that is turned back takes off the same
metal. The record only gets true cuts, and each one that is in doubt is left out: a tool that
leans in that frame or comes from below, an operation with a leaning or a rotary move, an arc
out of XY, and an arc that the rounding of the turn could make a full circle. The cuts of the
setup that asks are not in it, as before: the box is the stock that comes in. The lower top
needs a proof for each place, and no reading at points: a cusp or a thin wall between two
columns ends the proof, and the higher top stays.

**What was dropped.** The way of the issue: a second record that starts from the turned mesh.
Each piece of a facet then has two places, one in each record, and a point must stand in both.
It would also read a cut that leans in the first frame. One record is less code, and it is
exact for a turn about Z, the job of the issue.

**Limits, on the safe side.** In a setup that leans, a level floor of the record slants, so the
proof mostly fails and the higher top stays. The four sides of the box, and a stock that is a
box or a round, are read as before. What only a leaning cut or a cut from below took off, seen from
the frame before the angled turn, still counts as stock in a later setup. The way round is a
rapid over the raw top of the stock.

**Limits that are not new.** Where the proof fails, the later cuts are read as the cuts of Setup1
are, with the limits of #9406 and #9460.

**What it costs.** One more sweep of the later cuts for the record, and the proof (at most
20,000 parts, one time for each box). A stored path reads out of
date one time, where the stock is a model, a turn is no quarter turn, and a setup between that
turn and the path cut it.

**To change it later.** Low: `Record::of` in `rest/unseen.rs` calls `later_cuts::recorded`,
`reach` there calls `Record::lowered`, and `round_rim::write_salt` calls `later_cuts::any`.
