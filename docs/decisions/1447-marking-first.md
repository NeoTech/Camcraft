## #1447 - marking first on the jet kinds (one slice)

Taken unattended under the Autonomous Work Law. This slice covers
the issue's "Marking first" only. Common-line toolpaths, the nest option and
the MCP option on a nest wait on #2160 and #2161. The common-line kernel
merged earlier (PR #5339).

**What was decided.**

1. **Where the flag lives.** The flag is `OperationMeta::marking`, not a field
   on `LaserOp`, `PlasmaOp` or `WaterjetOp`. `OperationMeta` already holds the
   op's place in the program (`order`). The flag is also about place, and it
   does not change the toolpath, so the generation stamp and the toolpath
   cache stay as they are. One field covers all three kinds, so there are no
   three copies to keep in step. It also keeps the slice away from the
   param structs and their DTOs, which open PR #6685 (#5052) is changing,
   and away from `params.rs` (over 400 lines).
2. **Jet kinds only.** `marking_first::is_jet` covers the Laser, Plasma and
   Waterjet Profile. `SetOperationMarking` refuses the flag on any other kind
   by name. A flag left on an op after `ChangeOperationKind` to a kind that
   is not jet has no effect (`phase_of`), and the save drops it (`wire.rs`).
   A file that states the flag on a kind that is not jet is refused as
   corrupt at load, because this build never writes one.
3. **The order law.** The program sort key is now
   `(setup rank, run phase, position)`. `run_phase` is `MARKING` (0) for a
   jet op that has the flag and `CUT` (1) for every other row, Pause and
   Home entries included. `setup::operation_order` and
   `program_entry::sequence` both use it, so posting, the sim, rest,
   machine checks, regenerate and the list walk agree. Marking passes move
   ahead only inside their own setup ("the same sheet or setup"). Among
   several marking passes, and among the cuts, the list order stays. The
   saved `order` does not change, so clearing the flag (or undo) puts the op
   back where it was. The model is `CutPhase::Marking` of
   `camcraft_geometry::nesting::cut_order` (#2159). `run_phase` and
   `phase_of` are the small hook that #2161 asks for ("clean hooks for
   marking-first"): a nest's sheet toolpath can call the same key.
   Setting or clearing the flag moves ops in the program, as a reorder
   does, so the stamp of each moved op (which reads the ops ahead of it)
   goes stale. The post then refuses with "regenerate before posting"
   until the ops are generated again. It never posts the old order.
   Commands that rewrite the stored positions (a new op, a Pause / Home
   entry, a reorder, a pattern folder) count them over
   `program_entry::positions`, the walk without the run phase, so the
   phase sort never lands in `order`. `ReorderOperation` refuses by name a
   move across the marking line of a setup, which would change nothing
   that runs. The post gate's sheet phase (`posting_marks::phase_of`)
   reads the same flag: a marking Plasma Profile marks and does not cut,
   so a Center Punch after it is no refusal.
4. **How it is set.** It is set by one undoable command,
   `SetOperationMarking`, and the MCP tool `set_operation_marking`
   (`{ name, marking }`), in the same way as `mark_operation_reviewed` and
   `set_operation_coolant`. A paste does not copy the flag:
   `PasteOperation` copies the op and not its meta, as it already does for
   the label. This slice adds no UI checkbox.
5. **File format: the conditional v105 step.** Without a version, an old
   reader would ignore the unknown key, post the cuts first and lose the flag
   on the next save. So a file with a marking pass is written at
   `MARKING_PROJECT_VERSION` (105), above #7882's v104 (contour tab
   positions), in the `max_chip_load_version.rs` pattern. A file that holds
   both a marking pass and stated tab positions is written at v105. A file
   without a marking pass keeps the version it had. No golden file changes
   and no existing file changes. This build reads v105 natively. A
   compile-time assert stops the build if `PROJECT_VERSION` moves away from
   88. (The PR first took v104; #7956 took it on main first, so the step
   moved to v105.)

**Why not a field on each op struct.** Three structs, three DTOs, and every
struct literal (tests and UI) would need the field. Nothing in the motion
crate reads it, because the flag orders ops and does not change a path.
