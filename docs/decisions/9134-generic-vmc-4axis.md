# Register the clean-room generic 4-axis VMC (generic-vmc-4axis)

## #9134 - generic-vmc-4axis: an A unit on the left of the generic VMC

**What was decided.** `generic-vmc-4axis.mch` registers in the built-in
machine library (`MACHINES` + `embedded()` in `crates/app/src/posting_files.rs`)
as the 4-axis sibling of the 3-axis `generic-vmc.mch` (#9069): the same
moving-table VMC with a rotary nested in the table branch
(`table` root, `Y` saddle, `X` slide, `A` rotary; the `Z` head beside
them).

- **The unit is on the left, and +A turns the work about -X.** The `.mch`
  states `axis` `[1.0, 0.0, 0.0]`, as `tormach-770mx-microarc4.mch` does: a
  positive A turns the TOOL about +X relative to the work
  (`assets/machines/AGENTS.md`), so the platter turns about -X. The vector of
  the `.mch` is for the tool and the axis of a URDF joint is for the work, so
  in one frame the two are opposite. The joint has `1 0 0` in the frame of
  the bed; the `.mch` turns the bed by 180 degrees about Z (#9069), so that
  is -X of the machine. A test poses A90 and compares the turn of the platter
  with the `.mch`.
- **The A joint is on the centerline.** A revolute joint turns about the line
  through its own origin. The joint has the origin Y -58, Z 930 mm, and the
  platter meshes state the opposite offset. With no origin (the first two
  drafts) the platter turned about the floor of the machine and was off the
  table at A90; no check found it, as the check poses A at 0.
- **The meshes of the unit do not change.** They were made at the end of the
  table that is on the right after the turn of the bed. The `<collision>`
  origins turn them to the other end. A new export was the other choice; the
  origins keep one source for the shape.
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
- A unit on the right end of the table (the first draft): dropped at the
  request of the maintainer. A right-side file can come later, as for the
  microarc4 pair.
- Reusing the 3-axis `preview.png` under a new name (dropped: the first
  draft shipped a byte-identical copy; the redesign renders a real
  new 4-axis preview, `preview-4axis.png`).

**What it would cost to change later.** The other side of the table is the
`<collision>` origins of the three meshes and the X of the work offset in the
README. The A sign is `axis` in the `.mch` with the joint axis in the URDF, and
the test holds the two together. One URDF for the two machines needs a loader
that accepts a joint with no letter, which is a rule change in the reader.

**What the check judges.** `camcraft-sim check` judges the machine limits and
the mechanical limits of an indexed-A program on this machine. The machine
model is judged at A0 only: each move at another A is NOT JUDGED on it.
