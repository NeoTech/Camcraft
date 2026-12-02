## #3568 - Multi-Axis Deburr: the bottom guard holds the shank and the holder

**Decided.** The bottom guard of the Multi-Axis Deburr (`clipped` in
`crates/motion/src/multiaxis/deburr_axis.rs`) now uses the lowest point of
the complete posed tool. This point comes from one new function,
`deburr_clear::tool_floor`. It takes the cone, the shank band and the holder
band. The clearance rule in `deburr_clear::clear` uses the same function, so
the two rules cannot read a different tool. A band takes the lower of its two
axial ends, so an axis with a negative Z component cannot hide a band end.
A band with a non-finite or negative dimension gives no floor, and the pose
is refused.

This PR also adds degenerate-input pins and a seeded fuzz pin of the kernel
(item 4): a zero-length edge, a zero-area facet, duplicate facets, coplanar
faces, a zero-thickness sheet, NaN and infinite vertices, an empty mesh, and
12 perturbed bricks. The fuzz uses a local linear congruential generator, so
no new crate is necessary.

**Why.** Before this change, a shank wider than the cone went below the
bottom window on a tilted pose. The pin
`a_wide_shank_on_a_tilted_pose_stays_above_the_raised_bottom` measured the
shank 0.4 mm below a window at Z 6. Only the fixture and table gate saw it.

**Dropped.**
- A separate refusal message for a shank below the bottom. The guard trims
  the edge, as it does for the cone. An edge with no remaining length is
  counted in the existing "skipped" note, which names the bottom window.
- Items 1, 3 and 5 of #3568. They stay open on the issue:
  - Item 1 (box and rest stock) needs a model of the stock that the posed
    moves remove. That is new design work.
  - Item 3 (the rotary axis of Axis4 from the machine) crosses the app and
    the machine model.
  - Item 5 needs a build or a machine to answer.

**Cost to change.** Low. The floor is one function with two callers.
