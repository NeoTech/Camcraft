## #5685 - Keep the UI test source-size limit

**What was decided:** Move the unchanged clipboard review-note regression test into `tests/clipboard_review_notes.rs`. Register that child module in `egui_app/tests.rs`. Keep the existing source-size limits.

**Why:** The parent test module exceeded its 5,524-line limit by one line. The clipboard test forms a separate domain and can use the existing parent harness. This extraction restores the limit and preserves the test assertions.

**Considered and dropped:** Raising the limit would allow the large module to grow. Deleting assertions or the test would reduce regression coverage. Neither is necessary.

**Cost to change later:** Low. The test can move to another clipboard test module without a product behavior change.
