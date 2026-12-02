## #3614 - Split window startup from the native shell

**Decided:** Move `run_windowed` to `shell_window/run.rs`. Keep `shell_window/frame.rs` unchanged because it is below 400 lines on the current base.

**Why:** The startup function forms a clear module seam. The current frame module does not need another split to meet the file-size rule.

**Considered and dropped:** Split the frame module again. It adds file churn without solving a current file-size issue.

**Cost to change later:** Move the function between sibling modules and update the re-export.
