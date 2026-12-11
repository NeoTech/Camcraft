## #6374 - Import wiring, the record of found threads, `list_threads` (slice S3)

**What was decided.** A STEP import scans its final meshes once for modeled
internal threads and keeps the finds as a record on the model. The record
changes no facet and no toolpath. `list_threads` (read-only MCP) and a count
in the `import_model` answer show it. No version step of the project file.

1. **A plain scan type in `geometry`.** `thread_scan::{ThreadScan,
   FoundThread, ScanState}` hold plain numbers and texts. The kernel types
   exist on native builds only, and `StepMesh` exists in the browser build too,
   so the field cannot hold them. The detector's output is mapped in
   `geometry/src/step/threads.rs`.
2. **The scan runs once, after the budget retry loop.** `read` hands the final
   `meshes` to `threads::attach` as it returns. The facet index of a solid
   starts where the facets of the solids before it end, the order in which
   `finish` pushes them. Pins: `a_file_that_needs_a_budget_retry_gives_finds_for_the_final_mesh`
   and `a_file_with_two_solids_gives_each_find_the_facet_offset_of_its_solid`
   (each facet of each range lies in the crest-root band and the extent of its
   own find; the second solid is the same file moved 100 mm in X, so a missing
   offset puts the ranges on the wrong solid).
3. **A scan never refuses an import and never reads as "no threads".** A sheet,
   an open mesh, a mesh the detector refuses, the face budget and a cancel
   give `NotChecked(reason)` for that part of the file; the finds of the parts
   that were scanned are kept; one note says so. Pins: the four
   `scan_tests` in `threads.rs` and `a_sheet_is_not_checked_and_the_import_says_so_once`.
   A file with several solids and one unscanned part is `NotChecked`, not complete.
4. **Class B1 and B2 (plan 6.5).** `classify` gives the class B2 reason (no
   bore can be built: cut by another feature, end not buildable, profile not
   measured, cone entry and blind thread "not built yet") and the class B1
   list (tapered, flank angle, multi-start, partial, pitch not constant). The
   words equal the refusals of `thread_plug::from_find`; the test
   `each_cause_reads_as_the_plug_reads_it` and the two after it compare them
   for each cause and each end kind. A B2 reason beats a B1 one. The public
   plate model reads as two M8x1.25 finds, class B2 "cut by another feature",
   as the plan said it would (`the_plate_gives_two_m8x1_25_finds_cut_by_a_counterbore`).
   The detector reads the counterbore end of each plate thread as a general
   face, so the find says `through: false` (not true, as the plan's measuring
   script had it); the class B2 reason is the same either way.
5. **The match to the tables is not saved.** `ModeledThread::new` makes the
   fit, the label and the cause from the measurement with `thread_table::fit`.
   A record read from a file is matched again, so a table fix reaches saved
   projects and the file holds no spec to keep in step.
6. **The record is stamped with the revision and the facet count it was landed
   with** (`ModeledThreads { rev, len, record }`, the `brep_faces` and
   `source_faces` pattern). Other facets landing later make it stale: the
   zones stay, `ranges_valid` is false and `list_threads` says "not
   replaceable, model changed since detection". The import, `UpdateModel`, the
   duplicate and the undo of a delete write it. `UpdateModel` drops the old
   record unless the call states a new one (`with_threads`), so a re-import never
   keeps the finds of other facets; `keeping_fidelity()` (the repair) keeps it
   stale, as plan 5.4 says. A copy of a stale record stays stale.
7. **The project file keeps it** under `modeled_threads` (rev, len, the
   measurement of each find, the facet ranges, the unit that was assumed for a
   file with no unit, and the reason when not checked). The key is lenient and
   has no version step (plan 5.5): an older reader drops it and reads the model
   as "threads not checked". The loader drops, with a logged note, a record
   with a number that is not valid, an axis that is not a unit direction, a hand
   that is not right or left, a text too long, a range outside the saved facet
   count, an unknown key or a value that does not read (pins in
   `the_record_rides_the_project_file_and_a_record_that_is_not_valid_is_dropped`).
8. **`list_threads`** is on the read-only list. It answers `checked`:
   `complete`, `not_checked` (a scan that did not finish, or STEP text with no
   record) or `not_applicable` (no STEP text). It lists the finds and no
   callouts: the callout record is slice S6a. `import_model` answers
   `modeled_threads` (a count) and, when the scan did not finish,
   `threads_not_checked`. The scripting `cam.import` result is not changed.
9. **File-size rule.** `step.rs` was at 400 lines; its header comment is
   shortened (no code change) to hold the rule. The wiring in the large files
   (`entity.rs`, `apply.rs`, `update_model.rs`, `tools.rs`, `mod.rs`) is net
   zero lines by the same kind of edit.

**Why.** The plan (6.1, 5.2, 5.5, 6.7) wants the scan once on the final mesh,
the finds as a record, the guard to read zones whatever the facets are, and a
scan that did not run to be named. This slice only records; S4 reads the zones.

**Dropped.** Kernel types in `StepMesh` (not in the browser build). A second
read of the file for the scan (a second kernel run on every import). Saving
the matched spec (it would need a name lookup and would go stale with the
tables). A version step for the key (plan 5.5: lenient). A `scan: bool` switch
for the "bit-identical with and without detection" pin: the pin compares the
facets with the kernel's own meshes (`the_facets_are_the_kernels_own_with_the_scan_or_without_it`);
the scan takes shared references only.

**Cost to change.** The match windows are `thread_table_fit.rs` constants (S1).
The class texts are one function (`classify`) and its tests. The key can be
widened later because an unknown key reads as a dropped record, never a refusal.

**Not exercised here.** No UI shows the record (S9). No toolpath, post, stock
simulation or gouge check reads it (S4 and S8). Open and partial solids
(`partial_mesh`) are reached through the open-mesh arm only by a unit test
that opens a mesh by hand, because the kernel refuses the bent-weights fixture.
