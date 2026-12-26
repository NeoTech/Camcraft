# generic-vmc — open 3-axis VMC machine model

A generic 3-axis vertical machining centre for the CamCraft simulator,
written from scratch so the project ships no vendor geometry.

## Provenance (clean-room)

Every mesh in this folder is original geometry, authored from scratch in
the parametric CAD source `generic-vmc.sc` (SolidCraft design: six solid
bodies, user parameters `TravelX`, `TravelY`, `TravelZ`). No vendor
model, mesh, drawing or documentation was copied, adapted or traced. The
only references were public conventions:

- RS-274 / ISO 841 axis lettering and direction sense
- the moving-table architecture common to vertical machining centres
- CamCraft's own machine-model grammar (`assets/machines/AGENTS.md`)

All dimensions (2300 x 2000 mm bed, 1600 x 400 mm table, 1200 mm
column, travels X 1270, Y 508, Z 635 mm) are the author's own choice;
they carry no vendor claim and no trade dress. The travel values are
round metric numbers, not any maker's spec.

## Layout

- `generic-vmc.urdf` — kinematic tree (SI units; meshes scale 0.001)
- Bed link: `base.stl`, `column.stl`, `yrail_left/right.stl` (saddle
  ways), `zrail_left/right.stl` (head ways), `column_motor.stl` (Z
  servo), `pendant_arm.stl` + `pendant.stl` (control station)
- Saddle link: `saddle.stl`, `xrail_a/b.stl` (table ways),
  `nut_housing.stl` (X ballscrew nut)
- Table link: `table.stl` — six T-slots, 18 mm wide, cut the full length
- Head link: `head.stl`, `head_motor.stl` (Z-axis servo cap)
- Spindle link: `spindle.stl` (cartridge), `spindle_flange.stl`,
  `spindle_nose.stl`
- `generic-vmc.sc` — editable parametric CAD source of all the above
  (user parameters `TravelX`, `TravelY`, `TravelZ`)

Use with `camcraft-sim check --machine ../generic-vmc.mch` (the `.mch`
sits one folder up and points here through its `urdf.file`).

## Poses and limits

The modeled pose (all joints 0) is the machine's home end: saddle snug
against the column way-rails, table at the -X end of its slide, head at
the top of the Z stroke (machine Z0 = top of travel, `safe_retract 0.0`).
At home the spindle axis (x 0, y 92) sits over the table with a ~440 mm
overhang from the column face, as on a real VMC. Every stroke is
single-direction from its home end; the `.mch` joint `zero` values place
machine X0/Y0 at mid-stroke (635 mm / 254 mm), so the default work origin
sits mid-slide and the whole `-L..L` program band is realizable. Setups
that move the work origin change the `zero` values (or the WCS), and the
sim refuses physically-unreachable moves as mechanical limits, like a
real machine.

Collision facts (computed, at the modeled extreme poses): the saddle
sweeps its full 508 mm stroke clear of the column rails by 12 mm and
stays on its ways; the table keeps at least 850 mm of rail engagement
through its 1270 mm stroke; the spindle nose at Z -635 reaches 170 mm
below the table top (775 mm); the head bottom at Z -635 stays 90 mm
above the table top. Tool coverage: the spindle axis sweeps the table
over 350 of its 400 mm Y width and 1270 of its 1600 mm X length — the
rest is overhang space for clamps and fixtures, as on real machines.

## 4th axis (generic-vmc-4axis.mch)

The same machine with a left-side A trunnion on the table, axis along
X (`axis [1, 0, 0]`, the left-side convention, same as the shipped
microarc4 precedent): a low-profile unit bolted to the table's -X end
(top at the rotary centerline), a 200 mm platter cantilevered on its
inner face, and a hub — `rotary_base.stl` rides the table link,
`rotary_platter.stl` + `rotary_hub.stl` are the revolving `platter`
link on the `a_rotary` revolute joint (±360°). `nose_to_axis` 310 mm,
`axis_to_table` 155 mm, both measured from this geometry.
`generic-vmc-4axis.urdf` is a separate URDF (a 3-axis `.mch` must not
point at a URDF with an unmapped joint). Validation example: work
bolted to the platter face (which faces +X), `--wcs G54=-585,104,-310`,
`--indexed-a +X`, cuts at the work's far end from the face clear the
spindle stack.

Collision facts (computed, at the modeled pose): the platter sweep
clears the table face by 55 mm; the unit's low profile keeps the
spindle envelope clear beside it; deep cuts close to the platter face
can meet the disc or unit, as on a real trunnion — the sim judges those
moves against these meshes.

