## #6442 - A refusal that names its field gets one row action

**What was decided.**

- A generation refusal can name the field of the operation page that the user corrects. The key is the row's label. It rides `GenError::Field`, `CommandError::MachiningField` and the stored `GenFailure::field`. The project file keeps it as the optional `field` key of the failure record (`FailureDto`). A record without a field writes no key.
- The first refusal that names a field is the undecided Side of a 2D Chamfer on picked rings (`contour_auto_pick.rs`, #6382). Its message is unchanged. Other refusals name no field yet.
- The Issues row of a failed operation shows `Show field` (`Fix::Correct`) when its record names a field. Without a field it keeps `Regenerate`. A stale path keeps `Regenerate`.
- The action opens the operation, opens the section that holds the field, files a field-find request (#6443: the page scrolls to the row; a number or check control also takes the focus, the Side combo does not) and, when the record holds a spot (`GenFailure::at`), moves the camera to it with `actions::frame_at`. It writes no value.
- The table that maps a key to a row and a section is `issues_card/refusal_field.rs`. The table lists Side for the 2D Chamfer and for the Contour, whose pages draw that row on Geometry. A key whose kind has no entry opens the operation only.

**Undo.** The action is not an undo step. It selects the operation, and selection is the ephemeral `Select` command that is not on the undo timeline (`History::execute_ephemeral`). The camera move, the scroll and the focus are view state. The user's correction is an ordinary edit command and is undoable. The test `show_field_opens_the_operation_at_the_side_row_and_writes_nothing` checks that the history length does not change.

**Why.** The refusal already says what is wrong. The user then needs the field. A message cannot carry the field safely in text, so the key is a typed value. A new variant keeps every existing refusal as it was: the text and the matches that read the text do not change.

**Dropped.**

- `Show field` on every failed row (an operation without a key would open its page only). It would remove `Regenerate` for failures that need no correction.
- Adding the Side row to the command search table of #6443: the search would list a row that the user did not ask for. The refusal table is separate.
- A field key inside the message text. A reader of the text would have to parse it.

**Cost to change.** A new key needs one line in `FIELDS` of `refusal_field.rs` and the generator site that raises `GenError::invalid_field`. A key that no page row has opens the operation only. The `field` key of the project file is optional and ignored by older readers.

**Left open.** The refusal dialog of the post (`post_refusal.rs`) is not changed: its refusals are post refusals, not generation refusals. Each other deterministic generation refusal needs its own key (one issue each).
