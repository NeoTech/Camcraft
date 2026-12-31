## #9398 - The cuts after an angled turn can take the box over a carried model down

**What was decided.** The box over a carried stock from a model asks the exact record of the
cuts what still stands (#9373). A turn that is no quarter turn drops that record, so the body
before the turn was asked, without the cuts of the later setups. A boss that a turned Setup2
cut away still counted as stock in Setup3, and a clear low rapid was refused. Now there is a
second record: each later cut is turned back into the frame of the first one and made there
(`rest/later_cuts.rs`). It does one thing: it takes the top of the box down to a height over
which it proves, over the whole stock, that no metal stands.

**A second cause.** After an angled turn the grid columns stand up to two cells past a wall at
its old height, so that no law reads too little stock (#9351). Setup2 cut the boss away with
1 mm of room, and some of those columns stayed at the raw top. So the height to prove comes
from the second record, and not from those columns.

**With no proof, nothing changes.** Then the box is the one of #9373, from the record without the
later cuts, to the last digit. The second record is not asked at points for the answer: points
can miss a thin strip between two passes, and the raw boss held the box up there before. So
these still count the raw boss as stock: a boss that a taper, a drill point or an arc that is
not level cut away, and a boss of which a strip is left. A ramp of a flat end mill proves the
air only over its higher end, and a ramp of a ball or a bull mill proves nothing. So a boss
that only such a ramp cut away, from a start over the boss, still counts too.

**Why this is safe.** The turn is rigid, so the cut that is turned back takes off the same
metal. The record only gets true cuts, and each one that is in doubt is left out: a tool that
leans in that frame or comes from below, an operation with a leaning or a rotary move and all
that come after it in its setup (the next one need not state its pose), an arc
out of XY, and an arc that the rounding of the turn could make a full circle. The cuts of the
setup that asks are not in it, as before: the box is the stock that comes in.

**What was dropped.** The way of the issue: a second record that starts from the turned mesh.
It would also read a cut that leans in the first frame. One mesh is less code, and it is exact
for a turn about Z, the job of the issue. A form that read the second record at points where
the proof failed was dropped too: it let a rapid through a strip of 0.05 mm that was held before.

**Limits, on the safe side.** The four sides of the box do not come in for a later cut: the proof
says nothing about them. In a setup that leans, a level floor of the record slants, so the proof
mostly fails. What only a leaning cut or a cut from below took off, seen from the frame before
the angled turn, still counts as stock in a later setup. The way round is a rapid over the raw
top of the stock. A stock that is a box or a round is read as before.

**What it costs.** One more sweep of the cuts for the second record, and the proof (at most
20,000 parts, one time for each box). A stored path reads out of date one time, where the stock
is a model, a turn is no quarter turn, and a setup between that turn and the path cut it.

**To change it later.** Low: `reach` in `rest/unseen.rs` asks `Record::lowered`, `Record::of` there
calls `later_cuts::up_to`, and `round_rim::write_salt` calls `later_cuts::any`.
