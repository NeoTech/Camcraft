## #5170 - A tool that is not centre-cutting enters a 3D Pocket level from the air

**Decided.** A whole-model 3D Pocket enters each level by a plunge in the
air outside the stock (the #1950 air entry) in these three cases:

- The Adaptive plan, with any tool. Before, the ladder kept the air entry
  for centre-cutting tools only. A tool that is not centre-cutting took its
  own entry law, and that law ramped into the stock.
- Offset rings and Waterline started Outside, with a tool that is not
  centre-cutting. These rings now get the #1950 air band
  (`stock_band(r, true)`) and the stock outline, the same as the Adaptive.
  The start ring then stands off the stock, and `machining3d/hsm.rs` marks
  its air entry with the same `in_air` proof as the HSM plan.
- Any of the above with stock to leave. The air band is widened by the leave
  (`open_side::open_footprint`). Each level's centre area is the footprint
  shrunk by `r + stock_to_leave`. Without the widening, the first pass's disc
  overlaps the stock by the leave, and `in_air` is false when the leave is
  over 0.005 mm.

`feed_down` does not run the plunge guard on an air entry. The guard reads
solid from the path's own cleared columns, so it reads an air plunge outside
the stock as solid. The `in_air` proof already shows that the disc is clear
of the stock prism at every height.

The proof is made where the tool goes down (`hsm::air_at`, in the ladder
after `level_seam::seat_plan`), not carried from the plan. A start pick can
move a level's start off the plan's air point and into the stock. That level
then takes the tool's own entry law (a helix for a tool that is not
centre-cutting), and the air-entry note is not said for it.

The fixture check of the band (`open_side::air_band_refusal`) judges what the
cutter reaches: the planning footprint less the leave. Steel just past the
cutter's reach does not refuse an op with a leave. The refusal names the plan
that made the band and a remedy that fits that plan.

**Why.** The shop's order for an indexable face mill's entry (the tool is
not centre-cutting): 1. start in the air, clear of the part, wherever that
can be done, then feed in sideways; 2. where it cannot, ramp; 3. never
plunge into metal, unless the user asks for it on that operation. #1950
already plans the rule 1 entry. It was not
available to the one kind of tool that needs it most. With the default
leave of a rough, it was not available to any tool.

**Considered and dropped.**

- Air band for rings started Outside with every tool. This changes the
  paths of centre-cutting tools: one ring in the air at each level, and the
  fig8 kernel pins move. Nothing asked for it, so centre-cutting tools keep
  today's band.
- Accept the start ring's overlap by the leave in `in_air` (test the disc
  shrunk by the leave). This plunges the tool through a sliver of stock that
  the proof says is clear. Widening the band keeps the proof true.

**Cost to change later.** Low. The case is one boolean in the Pocket3D arm
of `generate.rs` (`rings_air`) and one argument of `open_footprint`. To give
the air band to all Outside rings, remove `!tool.center_cutting` and record
the moved goldens again.

## Restarts inside a level (rule 1 again)

**Decided.** On a level that is not an HSM plan or a shell, a pass start
inside the level for a tool that is not centre-cutting first looks for its
open side (`reentry::open_side`): the nearest end, within one tool diameter,
of an earlier straight cut of the level, from which a feed at the level
reaches the pass start inside the cutter-centre area, properly crossing no
planned path (`chord_hits_plan`) and no earlier cut (`moves_cross_prior`).
That end's disc is cleared, by the proof `disc_into_solid` already gives a
plain plunge. The pass plunges there and feeds in sideways. Where none is
proved, the old law runs unchanged: a clean helix or ramp, else the named
plunge over a cleared core (#3885).

**Why.** Rule 1: start clear where it can be done. A restart inside a ring
level nearly always has cut metal one step away. A helix onto the uncut band
is rule 2, the fallback.

**Considered and dropped.**

- A point inside a cut segment instead of its end. The lead-in would meet
  the earlier cut at a T, and rounding can make `verify` read that as a
  crossing. Ends meet exactly.
- Refusing the last-resort plunge over a cleared core (rule 3). That reverses
  the #3885 law for every tool that is not centre-cutting, on crossing hops
  too. Left to the maintainers.
- The Adaptive's restarts. Its chords at depth are not proved against the
  stock that the plan has not cleared yet.

**Cost to change later.** Low. It is one call at the top of the
non-centre-cutting arm of `reenter`, and the reach is one number.
