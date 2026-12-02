## #4695 - The rest model reads a ramp or a helix at its shallower Z

**What was decided.** `verify::rest::move_cuts` records the cuts of one
cutting move. A flat move keeps its one Z, as before. A move whose Z
changes (a ramp, a helix, a plunge) claims its shallower Z over its whole
XY span. It also claims a point chord at its deeper end, at the Z of that
end. Before this change, each chord of the move claimed the move's end Z
over the whole span. A rapid into solid stock under the start of a ramp
passed. Laws (c), (c3), (d) and (d3) read the same model, so this one
change covers them.

**Why.** Each claim is a true position of the tool: the tool was at or
above the shallower Z along the span, and at the deeper Z at the deeper
end. So the column surface can only rise against the exact sweep. A
verdict can get a new conviction from this, and never loses one. The
change adds no Z plane except the start Z of each sloped move. Thus the
plane-exact slicing of `reach.rs` stays at about the same cost.

**Considered and dropped.**

- The exact sweep: one Z for each column, from the lowest point of the
  chord within the tool radius. `Cut` carries one plane, and the deepest
  first walk of `surface_before`, `surface_steps` and the hidden law reads
  that plane. An exact reading changes all three readers and their order
  proofs. That is a larger change than this P1 needs.
- Chords split into pieces with a small Z drop each. Each piece adds a Z
  plane, and `reach.rs` slices the model at each plane. A helix entry in a
  model-driven path then slices the model hundreds of times more.

**Known cost.** The reading is conservative between the two ends of a
sloped move. A rapid that stops below the shallower Z, over the middle
of a ramp, and is not over a later flat pass, now convicts. The tool was
lower there in fact. A program normally cuts the level after its ramp,
and the flat pass clears those columns again
(`a_flat_pass_after_the_ramp_still_clears_its_columns`).

**One test changed its verdict.**
`midturn_hidden_backstop::the_same_walk_past_a_block_with_no_cavity_is_clean`
is now `..._hits_only_the_visible_stock`. Its walk descends from Z 0 to
Z -40 while it turns to B 80. The new start plane, Z 0, gives law (c3) the
block's wall samples. Beside the block the fixture's stock stands uncut
to Z 120, and the holder's bottom passes at Z 69..90. Thus the holder goes
through uncut stock, and `SweepHit { part: false }` is correct. Before
this change, no sample stood in that swing. An experiment with the old
reading plus only the Z 0 plane gives the same hit. Thus the cause is the
new plane, not a changed clearance.

**Cost to change later.** An exact sweep reading can replace
`move_cuts` and the three readers together. The pinning tests in
`crates/sim/tests/reach_laws/ramp_rest.rs` stay valid for it.
