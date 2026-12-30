## #3371 - Stock sim: the column engine cuts a form mill by its outline (second slice)

**What was decided.** The column engine cuts a form mill (roundover, cove,
ogee, V-groove, bead, or a drawn outline) as its own outline
(`stock_sim::FormOutline`, `simulate_form`, `dexel_form`). The field
engine and the display refuse a form mill by name
(`FIELD_FORM_REFUSAL`). No operation door opens: #3375 does that. The
issue stays open for the field engine.

- *Level moves, level XY arcs and plunges are exact.* The radius never
  narrows upward, so the lowest steel over a column is at the closest
  approach. It is read there in closed form, on a concave arc too.
- *Climbing moves have two bounds on a concave arc.* The arc is split into
  convex cones within 0.001 mm (`FORM_SAG`, the number of the solid law):
  chords for the outer bound, tangents for the inner bound. Lines and
  convex arcs are exact. The limit is along the normal of the surface. On a
  steep wall the difference in height is larger than 0.001 mm.
- *The gouge verdict reads the outer bound.* The stock that a later setup
  takes over reads the inner bound (`form::left_standing`). The stock that a
  setup probe reads behind a pattern folder does too
  (`rest::carried_placed_body`, #9266).
- *A pilot is steel that does not cut.* The verdict removes the columns
  that it goes through, so a pilot in the part is a gouge. The inner bound
  refuses a bit with a pilot by name, and the rest grid gives it no credit.
  The check of a pilot against uncut stock stays with #3375.
- *A reader that judges a gouge cuts the outline, in the outer bound.* The
  wall refinement (#2846) does so too (`refine_wall_cuts`): the cone inside
  the bit removes less, so it would hide an overcut beside a wall.
- *A reader that credits or carries stock, and knows no outline, gets a cone
  inside the bit.* It is the widest cone from the tip that stays inside the
  inner bound. The plan puts it in `cone`. It removes less than the bit, so it
  never counts standing stock as gone. The side rays of the carried history,
  the mark credits, the rim check and the rest grid read it.
- *A climbing chord needs no search on a cone.* The lowest steel of a cone
  over a column has a closed form (`cone_low`). A split concave arc is some 40
  cones, and one search for each made a climbing move slow. A helix still
  searches.
- *The rest digest* hashes the outline of a form mill, under a new byte
  that no other tool writes. The generation stamp did so already (#3369).
- *The cell of the grid* resolves the smallest radius of the outline
  (`FormOutline::feature`), not the body.

**Why not a new `SimOp` field.** The record of the first slice expected a
meridian field on `SimOp`. A field breaks each literal that names all the
fields: 227 of them in 104 files, and each open pull request that adds one.
The electrode outline (#1152) already has its own call, so a form mill does
the same.

**Considered and dropped.**
- *The rest grid sweeps the inner outline.* The first slice says that the
  rest grid sweeps what the program sim sweeps. For a form mill it does not
  yet: the cone credits less. The cost is air in a later rest operation,
  never a gouge. No operation cuts with a form mill, so no path changes
  now. #3375 can carry the outline into `rest::atoms` if the air matters.
- *One operation for each piece of the outline.* It repeats the operation
  name about 50 times, and no atom states a general convex arc.
- *Chords for all moves.* The exact reading costs less and has no gap.

**Cost to change later.** `simulate_form` is the one entry, and
`form::plan` is the one place that builds an outline from a tool.
