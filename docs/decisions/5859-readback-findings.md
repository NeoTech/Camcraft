## #5859 - the read-back report reaches clients as structured findings

### One structured view, built from the `Report`
- **Decided:** `posting::readback::ReadbackView` (`crates/app/src/posting_readback.rs`) holds a
  verdict, `blocks_post`, rows and `more`. A row has a rule id, a severity, a 1-based line or
  `None`, and a message. A finding is an `error` row with its line. A rule that did not judge is a
  `not-checked` row with its reason in the message. Clients read these fields. They do not read
  displayed text. Pinned by the unit tests in that file.
- **Why:** the issue asks that clients identify findings without parsing text. A message that
  holds a semicolon stays one row (test `a_finding_is_a_row_with_its_rule_and_line_and_fails_the_read_back`).
- **Dropped:** a second report type in `camcraft-gcode` (the `Report` already has the data); JSON
  built by each client.
- **Cost to change:** one file. Add a field to `ReadbackRow` and set it in `from_report`.

### The verdict has four words, and only `passed` means every rule passed
- **Decided:** `failed` when a rule has a finding. `not-checked` when no rule judged the program
  (`Report::unjudged`). `partial` when no rule failed and at least one did not judge. `passed` only
  when every rule passed. Tests: `a_report_where_nothing_was_judged_is_not_checked_never_passed`,
  `one_rule_not_checked_makes_the_read_back_partial_and_names_the_reason`,
  `only_a_report_where_every_rule_passed_is_passed`.
- **Why:** `Report::passed` is true for a report where nothing was judged. A client that reads it
  as "ok" would call an unread program safe.
- **Dropped:** two words (`passed`, `failed`); a "passed" with a note.
- **Cost to change:** the `verdict` branch in `from_report`.

### Only the Klartext post is read back; each other post is "not checked"
- **Decided:** `readback_of` runs the check for the built-in post `Heidenhain Klartext`. A program
  of any other post, a native bundle, several files and one file for each operation give one
  `not-checked` row with rule `read-back` and a reason. MCP test:
  `a_program_that_read_back_does_not_read_is_not_checked_never_passed`.
- **Why:** #2227 qualified the Klartext reader against the catalog. The RS-274 reader has no
  post-by-post qualification, so a verdict for it would be a guess.
- **Dropped:** running the RS-274 reader on each post (false findings that a user cannot act on).
- **Cost to change:** the first lines of `readback_of`.

### The findings are advice; the export gate is #5764
- **Decided:** `blocks_post` is carried. Nothing in this change refuses a post. A failed read-back
  does not stop the file from being written.
- **Why:** the issue says not to add the gate. #5764 owns it.
- **Cost to change:** none here.

### Not carried yet
- The planned and the posted value of a finding. `Finding` has a message and no value fields, and
  its constructors are in the files of #6565. A follow-up adds them to `Finding` and `ReadbackRow`.
- The Issues card rows and the "go to line" action: a separate PR (UI), after this one.
- The structured finding for the gate warnings and the script warnings of the post path
  (`posting.rs` joins them as text). This stays open on #5859.
