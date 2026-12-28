# generic-vmc — open 3-axis VMC machine model

A generic 3-axis vertical machining centre for the CamCraft simulator,
written from scratch so the project ships no vendor geometry.

## Provenance (clean-room)

Every mesh in this folder is original geometry, authored from scratch in
the parametric CAD source `generic-vmc.sc` (SolidCraft design: 19 bodies,
user parameters `TravelX`, `TravelY`, `TravelZ`). No vendor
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

The modeled pose (all joints 0) is the home end of each slide: the saddle
is at the column way-rails, the table is at one end of its slide, and the
head is at the top of the Z stroke (machine Z0 = top of travel,
`safe_retract 0.0`). The spindle axis is about 440 mm from the column face.

The meshes have the column on the -Y side. The `.mch` turns the model by 180
degrees about Z (`root_frame`), so in the simulator the column is at +Y and
the operator is at -Y, as on a real mill with one column. The tool goes to +Y
when it goes to the column.

Each stroke goes in one direction from its home end. The `.mch` joint `zero`
values (635 mm and 254 mm) put machine X0 Y0 at mid-stroke. The joints permit
X -635 to 635, Y -254 to 254 and Z -635 to 0. That is half of the `travel` in
the `.mch`: `travel` holds each program that is as long as the slide, whatever
its zero is, and the joints hold the real stops. The simulator refuses a move
past a stop as a mechanical limit. With another place of the work, change the
work offset (`--wcs`).

Collision facts (computed, at the modeled extreme poses): the saddle
sweeps its full 508 mm stroke clear of the column rails by 12 mm and
stays on its ways; the table keeps at least 850 mm of rail engagement
through its 1270 mm stroke; the spindle nose at Z -635 reaches 170 mm
below the table top (775 mm); the head bottom at Z -635 stays 90 mm
above the table top. Tool coverage: the spindle axis
goes over 1270 of the 1600 mm of table X, and over 350 of the 400 mm of table
Y. The strip that it does not reach is the 50 mm on the operator side. At X0
Y0 the tool is 96 mm from the column-side edge, and the Y stroke goes 158 mm
past that edge.

The table mesh has its T-slots, so it is not convex. The simulator proves a
hit only between convex bodies: a tool that goes into the table gives "NOT
JUDGED", not "FAIL" and not a pass.

## 4th axis (generic-vmc-4axis.mch)

The same machine with an A unit on the left end of the table. The platter
has a diameter of 200 mm, faces +X, and has a hub of 20 mm.
`rotary_base.stl` is on the table link; `rotary_platter.stl` and
`rotary_hub.stl` are the link `platter`, which turns on the joint
`a_rotary` (±360 degrees) about the centerline of the platter.
`nose_to_axis` 310 mm and `axis_to_table` 155 mm are measured on this
geometry.

The `.mch` states `axis` `[1, 0, 0]`: a positive A turns the tool about +X
relative to the work (RS-274), so the platter turns about -X. The shipped
`tormach-770mx-microarc4.mch` has the same sign. The meshes of the unit were
made at the other end of the table; the URDF turns them into place (its
header has the numbers).

`generic-vmc-4axis.urdf` is a separate URDF: a 3-axis `.mch` cannot point at
a URDF with a joint that it does not map.

To check a program with the work on the hub face, and program zero on the
face and on the centerline: `--wcs G54=-205,-104,-310 --indexed-a +X`. The
check judges the machine limits at each A index. It does not judge the
machine model there: each move at an A other than 0 is NOT JUDGED on it.

At the modeled pose the platter clears the table by 55 mm. The top of the
unit is as high as the centerline, so a deep cut near the platter can meet
the platter or the unit.
