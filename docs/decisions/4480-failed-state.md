## #4480 - A stored Failed state for an operation

**Decided.** A refused generation writes a `GenFailure` record (reason,
spot, the stamp of the inputs it read) on its operation through the new
command `RecordGenerationFailure`: one undo step, as a successful
generation is. The same step clears the stored success stamp of the old
cache (undo puts it back), so that cache never reads current again until
a successful generation: not after an edit back to its inputs, not after
a second refusal replaces the record, and not in a reader that ignores
the record (review of 878a212, B2 and F1). `status_of` reads the new `OpStatus::Failed` first while the
live stamp equals the record's stamp. A successful `GenerateOperation`
removes the record (its undo puts it back). The one derived state of #5488
(`OperationState`) maps it to the word `Failed` with the reason, so the
Properties band and pill, the Browser row and pill read it from one place.
The post gate refuses `Failed` by the reason. The old cache stays on screen
for reference, worded "N moves from an earlier run, not current".

**Choices where the design note leaves one.**

- *Where the record lives.* A separate optional component, not a field of
  `Operation`: every literal and comparison of `Operation` stays as it is,
  and `still_current` of a background generation is unchanged.
- *The stamp of a background failure.* The record takes the stamp that the
  run read when it staged (`StagedGeneration::inputs_stamp`), and is
  written only while the operation still has that stamp
  (`RecordGenerationFailure::for_inputs`). A failure is a record about the
  inputs that it saw, so a run that fails on old inputs after an edit
  records nothing for the new inputs (the refusal line still shows). This is
  the rule of the success path (`still_current`).
- *Inputs that cannot be stamped* (for example the stock is gone): no
  record (review F4). Each incomplete input set has the same missing
  stamp, so a record could not say later whether it still applies; the
  refusal line still shows, and the cache reads Stale (the post refuses
  it). Dropped: a stamp for incomplete inputs (more code in the stamp of
  every kind, for a case that the refusal already covers).
- *A refusal about the program ahead* (previous-operations rest mode):
  the record notes it (`ahead`) and applies only while the program ahead
  is still not ready, so a repair of the operation ahead ends it, also
  when the repair gives the same path (review F2). Dropped: a predecessor
  status byte in every rest stamp (each frame would then read the status
  of each operation ahead).
- *A spot that is not a finite point* is not stored (the record keeps
  the reason), so the file always loads again (review F5).
- *Undo safety* (review B1, B3): the generic delete (`DeleteEntity`, the
  Browser's Del) keeps the record for its undo, as `DeleteOperation`
  does; a background success is current only while the failure record is
  as it was when the run staged, so a refusal redone while the run was
  out is never lost to the undo of that success. A tool rename takes the
  stamp of an applying record again, as it does for an Ok cache.
- *The same failure twice* is no new undo step (a dead Ctrl+Z).
- *Order of words.* The live tool gate ("Blocked") stays before "Failed"
  (the design note: the tool gate is a live check before generation).
- *Project file.* One optional key `failure` on the operation (`stamp`,
  `message`, optional `at`, `ahead` only when true); no key when there is
  no record. No `PROJECT_VERSION` step (the design note's Rule 5 asks for
  one; the maintainer accepted the skip on #4480): the absent-field
  precedent of `area`, `coolant` and `after`, so each file without a
  failure keeps its bytes and older files load unchanged. An operation
  with a record has no success `stamp` key, so an older reader, which
  ignores the `failure` key, reads its cache as Stale and its post refuses
  it. A spot that is not a finite point, or a record without its `stamp`,
  is refused on load.
- *MCP and scripts.* `get_job`, the operation rows of `open_project` and
  a script's `cam.operations()` say `"status": "failed"` and add the key
  `failure` (message, spot or null) only for a failed operation (one
  function, `failure_view`). The TypeScript type `OpStatus` gains
  `"failed"`, and `OperationInfo` the optional `failure`.
- *Delete.* Undo of a delete brings the record back with the operation.
- *Regenerate all* still takes only Stale operations: a failed one would
  fail again on the same inputs.

**Dropped.** A field on `Operation` (touches every literal); a version step
(no reader needs it, and it changes the bytes of every file); recording the
failures of MCP `generate` and of Regenerate All in this PR (MCP keeps its
refusal text as the note says; both can write the same command later).
