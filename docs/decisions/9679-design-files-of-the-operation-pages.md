## #9679 - The design of each operation page is a text file that a test compares

**What was decided.** `crates/ui/tests/design/<kind>.txt` holds the design of
each of the 19 pages of `op_page/table.rs`. The test `op_page_design` draws the
page of a new operation with its groups and folds open, reads the layout, and
compares it with the file. One command writes the files; no other run does.

| Question | Choice | Why |
|---|---|---|
| What is in the file | Groups, rows, the name and kind of each control, columns and gaps in points | These are the design. A reader sees a change in the diff of the pull request |
| Where the field of a control comes from | The test edits each control and reads which field moved | The label or the table can name a field that the control does not write |
| Numbers in a text | `#` | A value belongs to a seed or a generator, not to the design |
| "One field for one parameter" | Compared by the exact path of the field. A switch and its value are one row | X and Y of a point, or From and Offset of a height, are different fields |
| `Feed per tooth (fz)`, `Plunge fz` | Named in the test as an exception | The Cutting data card shows the same feed in another measure |
| The old height editor and the fold header of egui | A list for each kind, compared exactly | A new one is red, and one that is gone must leave the list. So the list only gets shorter |

**Dropped.** Pictures of the pages: they differ between machines, and a diff of
two pictures does not name the row. A text that is made from `op_page/table.rs`
alone: it does not see what the page really draws.

**Limits.** Rows that another choice shows are not in the files. The files hold
one width of the window.

**Cost to change later.** Small: the text form is in one module, and the files
are written again by the command.
