## #4081 - Laser Profile on a whole placed DXF profile; picked chains wait for #1870

**What was decided.** Part 1 of #4081: a Laser Profile whose source is a
whole placed DXF profile (`SrcRef::Entity(<sketch>)`) generates. Every chain
of the sketch is read through its placement (`MoveSketch`) as world XY rings
and open runs (`operation/laser_sketch.rs`), and the generator takes the kerf
side of each ring from the nesting of the rings: outside on an outer
outline, inside on a hole, holes first. The generation door
(`sketch_model::generation_problem`) no longer refuses that source with "a
toolpath from the chains of a DXF profile is not generated yet". Picked
chains of a profile for a Laser Profile stay refused by name in
`source_problem` ("picked chains of a profile are not supported yet").

**Why.** Before this change a Laser Profile on a DXF profile was refused at
generation, and with no solid model the generator would have cut the empty
silhouette of no part. The whole profile is the smallest source that is
correct by construction: the rings' nesting fixes each kerf side without a
solid. Pinned in `crates/app/tests/machine/laser_dxf.rs`: kerf sides on a
moved plate, the verification gate and the Grbl laser post, and the refusal
by name of a hole tighter than the kerf.

**Considered and dropped.** Picked chains and per-chain side or direction
for the sheet ops (laser included). Open PR #5429 (#1870, plasma DXF picks
and per-chain overrides) changes the same seams (`source_problem`'s
selection allow-list and the `contour_sel` match in `operation/job.rs`). To
keep that PR's merge easy this change adds one arm in `contour_sel` and one
exemption in `generation_problem`, and does not touch the selection
allow-list. Laser picks on a DXF profile follow once #5429 has merged.

**Cost to change later.** Small: the whole-profile reader is one function in
its own file; a picked-chain source replaces the `SrcRef::Entity` arm with
the selection reader of #5429.
