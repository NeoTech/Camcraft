## #9069 - Register the clean-room generic 3-axis VMC (generic-vmc) in the machine library

**What was decided.**

- The machine model (v3) poses the slides at their END-STOP homes, the
  Haas-VF4-style convention: the saddle sits snug against the column
  rails (joint 0, y -298..202) and the table at its -X end (joint 0,
  x -1600..0). The URDF joint bands are single-direction from home
  (`y_saddle` 0..0.508 m, `x_table` 0..1.27 m, `z_head` -0.635..0).
- **The column is at +Y.** The meshes have the column on the -Y side,
  where the operator is. The `.mch` turns the model by 180 degrees about Z
  (`root_frame` `rpy` `[0, 0, 180]`), so the column is behind the work and
  a program move to +Y takes the tool to the column (ISO 841). The meshes
  do not change. With the turn, the X and Y joints have `sign: 1`.
- Machine X0/Y0 are at MID-STROKE: the joint `zero` is `L/2` (X 635.0,
  Y 254.0). The joints permit X -635 to 635, Y -254 to 254 and Z -635 to 0.
  That is half of the `-L..L` band of the `.mch` `travel`, which holds a
  program of the full length whatever its zero is. Z has `zero: 0`.
- The spindle stack sits in the front third of the head, its axis at
  y 92 - about 440 mm of overhang from the column face, a realistic
  VMC proportion. The tool covers 350 of the table's 400 mm of Y
  width over the X travel; the uncovered strip is the 50 mm on the
  operator side.
- Machine Z0 is the top of travel (`safe_retract: 0.0`, as every
  shipped Tormach file and `vmc.mch`). The spindle nose bottom is at
  z 1240 at machine Z0; the work origin is a set-up fact stated
  through the check's `--wcs` (the validation run puts G54 on the
  table top 775 mm: `--wcs G54=0,0,-465`) or, in a `.mch` that bakes
  one in, through the Z joint entry's `"zero"`.
- The library entry is named "Generic VMC 3-axis (URDF model)" so the
  picker shows both what it is and what makes it different from
  "VMC 3-axis" (the plain default, no URDF).
- The URDF folder ships inside `assets/machines/generic-vmc/` and needs
  no packaging change: `xtask/src/release_pack.rs` copies
  `assets/machines` whole (`ASSET_DIRS`), so the URDF and meshes ride
  the existing staging. Only the `.mch` text is compiled in
  (`embedded()`), which is the existing law: the URDF and meshes are
  read from disk beside the `.mch`.
- The collision meshes are exported with a 1.5 mm chord for the
  cylinders (spindle, flange, nose: about 1.1k triangles instead of
  ~74k, so the sim's per-move collision checks stay cheap); boxes
  stay at a fine export since they tessellate exactly.
- The head box was extended forward to carry the shifted spindle mount
  (560 mm deep, front face at y 250; the flange sits 18 mm inside it),
  so the cartridge and flange no longer overhang the head's front face.
- **The table keeps its T-slots.** So its mesh is not convex, and a tool
  that goes into the table gives NOT JUDGED, not FAIL (the check proves a
  hit only between convex bodies). A plain box would give the named FAIL,
  but the simulator window draws the same shapes, so the slots would not
  show. The README says it.
- `preview.png` ships in the folder: a picture of the model at X0 Y0 Z0,
  from the operator side, drawn from the shipped meshes. Nothing reads it in code yet; it documents the model for the
  PR and future machine previews.

**Why.**

- v2 posed X and Y mid-stroke at machine zero. That home put the
  spindle (hung near the column face) in front of the table's edge,
  so at the modeled pose the spindle missed the table, and 40% of the
  table's Y width could never reach the spindle - a real layout flaw,
  not a convention choice. v3 moves the homes to the end stops and
  the spindle stack forward to the head's front third, which covers
  350/400 mm of table Y and matches how a moving-table VMC is
  actually laid out.
- Machine program zero stays mid-stroke because the `.mch` travel law
  is `-L..L` (a machine-frame band like `-500..0` refuses legal
  programs, #457); the end-stop homes live in the URDF joints, and
  the `root_frame` and `zero` entries are the bridge between the two
  conventions.
- Z0 at top of travel follows the shipped `safe_retract: 0.0` law and
  keeps the model honest about what the file can know: the file
  cannot know the work offset, so the work origin is a set-up fact,
  not a machine fact.
- The registration itself is one `MACHINES` line plus one `embedded()`
  line, per `assets/machines/AGENTS.md` "Registering a library
  machine".
- The model's detail pass (v2) added way rails, servo housings, a
  pendant, a spindle flange and nose, and a table with six T-slots -
  19 meshes over the four links. v3 re-exported all of them on the
  end-stop frames. The detail parts only touch their carrier body at
  machine zero, so no clearance reading moved (0 overlaps; the sim
  checks pass as before).

**What was considered and dropped.**

- Baking the G54 work origin into the `.mch` as a `zero` offset:
  dropped, it would tie the machine file to one set-up.
- A `body` per part (#2591) instead of a URDF: dropped, the URDF block
  (#3638) is the newer law and `urdf` and per-part `body` refuse
  together.
- Shipping the first-pass six-body model: dropped in favour of the
  detailed second pass (T-slots, way rails, servo housings, pendant).
- `operator_side: "+Y"` for the column side: dropped, the axes would stay
  turned.
- v2's mid-stroke homes: dropped for v3's end-stop homes - see Why.

**What it would cost to change later.**

- Re-posing the homes moves every mesh re-export and the joint `zero`
  values; the `.mch` travel bands and the program-zero convention do
  not move. A different Z0 convention changes every stated `zero` and
  the README's pose section.
