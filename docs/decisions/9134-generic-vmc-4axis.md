# Register the clean-room generic 4-axis VMC (generic-vmc-4axis)

## #9134 - generic-vmc-4axis: a right-side A trunnion on the generic VMC

**What was decided.** `generic-vmc-4axis.mch` registers in the built-in
machine library (`MACHINES` + `embedded()` in `crates/app/src/posting_files.rs`)
as the 4-axis sibling of the 3-axis `generic-vmc.mch` (#9069): the same
moving-table VMC with a rotary nested in the table branch
(`table` root, `Y` saddle, `X` slide, `A` rotary; the `Z` head beside
them).

- **Left-side A convention.** The rotary states `axis [1.0, 0.0, 0.0]`,
  the left-side direction sense, following the repository's own shipped
  precedent `tormach-770mx-microarc4.mch` (the right-side file of the
  pair, #5666, states `[-1, 0, 0]`). The URDF `a_rotary` revolute joint
  carries the same `1 0 0` axis, so the `.mch` and the model agree.
  Both sides are legal; one file must pick one. The first draft of this
  PR put the unit on the table's +X end with the right-side `[-1, 0, 0]`
  vector; the maintainer asked for the other side, and the redesign
  moved the unit to the table's -X end (the platter and hub ride its
  +X face) and flipped the vector to the left-side `[1, 0, 0]`. The
  machine name, travels, strokes and both measured lengths are
  unchanged, so no pin content changes.
- **A separate URDF.** `generic-vmc-4axis.urdf` is a new file, not a
  joint added to `generic-vmc.urdf`. A 3-axis `.mch` whose `urdf.joints`
  maps X/Y/Z but points at a URDF that also has an `a_rotary` joint
  leaves that joint unmapped, and the loader refuses an unmapped-joint
  model rather than guess a pose for it. One `.mch`, one matched URDF.
- **Geometry.** All new geometry is authored from scratch in SolidCraft;
  no vendor geometry, mesh or documentation was used. `rotary_base.stl`
  rides the table link; `rotary_platter.stl` (a 200 mm platter) and
  `rotary_hub.stl` are the revolving platter link. The 19 STLs of the
  3-axis machine are shared with #9069, including its saddle X-rail fix
  (the rails sit under the v3 table home), which this branch merges so
  the two branches carry byte-identical shared files. `generic-vmc.sc`
  in the folder is the 3-axis parametric source; the rotary bodies are
  authored in the same SolidCraft design family and exported to STL,
  and a 4-axis parametric source saved beside it is owed follow-up
  work. `preview-4axis.png` is a new authored preview image (the first
  draft shipped a byte-identical copy of the 3-axis preview and was
  dropped).
- **Low-profile unit.** The rotary unit's top sits at the rotary
  centerline height, so the spindle envelope beside it stays clear for
  tool changes and cuts beside the unit. The platter sweep clears the
  table face by 55 mm.
- **Measured numbers.** `nose_to_axis` 310.0 mm and `axis_to_table`
  155.0 mm are measured from the authored geometry (the spindle nose at
  machine Z0 to the centerline, and the centerline to the table face),
  not copied from any vendor sheet. A travel ±360 degrees and the
  500/1000 deg-min A rates are the author's own choice.

**Why.** The simulator's machine-model collision check (#3638/#3641)
needs a URDF per kinematics; a 4-axis generic machine gives users a
shipped, provenance-clean 4th-axis example that the indexed-A path of
`camcraft-sim check` can be exercised on, without any vendor claim.

**What was considered and dropped.**

- One shared URDF with an extra joint (dropped: the unmapped-joint
  loader refusal above; also the 3-axis PR's pin
  `the_only_shipped_urdf_file_is_the_generic_vmc` exists precisely to
  force a conscious decision here - this PR renames it to pin the pair).
- A right-side A (`[-1, 0, 0]`, the first draft of this PR: the unit
  bolted to the table's +X end; dropped at the maintainer's request for
  the other side. A right-side variant can ship later as its own file
  if a need is shown, as the microarc4 pair does).
- Reusing the 3-axis `preview.png` under a new name (dropped: the first
  draft shipped a byte-identical copy; the redesign renders a real
  new 4-axis preview, `preview-4axis.png`).

**What it would cost to change later.** The A sign convention is one
vector in the `.mch` plus the URDF joint axis and the STL mirror (this
PR itself flipped it once, from right to left, at the maintainer's
word); the measured numbers are two fields. The separate-URDF decision
is the expensive one to reverse: merging the two URDFs back into one
needs the loader to accept unmapped extra joints, which is a rule
change in `crates/post`'s reader, not an asset edit.

Validation (on this branch, left-side redesign head): the app machine
suites (`files_m`, `files_n_to_p`) green with unchanged pin content -
the machine name, travels and strokes did not move; the post-engine
pins (machine_sides, machine_urdf, shipped_strokes) green;
`camcraft-sim check` PASS on an indexed-A program at the left-side
pose (`--wcs G54=-585,104,-310 --indexed-a +X`: stock, holder law,
machine limits, mechanical limits, machine model) and the 3-axis
machine of #9069 still loads.
