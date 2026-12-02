## #4773 - The fixture stack of a sinker electrode reaches its farthest corner

**What was decided.** `camcraft_tools::undercut::fixture_geom` widens the
flute radius and the stem radius of a `ToolKind::Electrode` to
`electrode::swept_radius`. That radius is the distance from the burn axis to
the farthest outline point, or half the diagonal of a rectangular face. The
post gate (`fixture_struck::op_hits`) and the generator (`steel_geom`) read
this one function, so the two cannot disagree.

**Why.** The fixture laws sweep coaxial cylinders. `Tool::geom()` gave an
electrode the radius X/2, so each face corner was outside the swept solid. A
fixture under the long side of the face did not block the post. That is a
silent collision (`P1`).

**Considered and dropped.**

- A change in `Tool::geom()` itself. About 30 callers read it: the tool
  preview, the tool body laws, the solid law of the NC simulation, the neck
  law. A wider `radius` there changes what those readers draw and judge for
  an electrode. `fixture_geom` is the documented seam for the fixture laws
  (#1444), and it is the smallest place that closes the gap.
- A rectangular (box) sweep in the fixture laws. This is exact, but it is a
  new law in `camcraft-sim` with its own mesh refinement. It is larger than
  this defect.
- Half the diagonal for a body electrode too. It is always sufficient,
  because the outline is centred in its extents. The farthest outline point
  is not larger and refuses less steel that is clear.

**Cost.** The cylinder is conservative. Steel that is inside the corner reach
but beside the face (for a 10 x 30 face: 5 mm to 15.81 mm out on the X side)
now blocks the post, although the electrode does not touch it. The user must
move that fixture or the burn. An exact box sweep would remove this cost
later; `fixture_geom` is the one place to change.

**Not changed.** `nc_sim::checks::verify_sections` reads the plain
`Tool::geom()` for its fixture laws. It was not examined for electrodes here.
