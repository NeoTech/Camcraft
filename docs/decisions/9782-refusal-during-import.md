## #9782 - A refusal is not overwritten by the import's seconds readout

**What was decided:** while an import runs, `poll_import` writes its
"importing ... Ns" line only when the status line holds no refusal. The rule
is the one the status toast uses (`status_alert::is_alert`). The poll for the
import's end and its result are not changed.

**Why:** the readout ran in each frame after the commands and before the
paint. From the import's first second on, it replaced a refusal before any
frame showed it. The progress card already shows the seconds.

**Considered and dropped:**

- To remove the readout from the status line: a larger change, and two tests
  of the default machine notices read that line.
- A clock seam for the import: the fault was not in the test alone.

**Left as it is:** the result of the import, and the start of the next queued
one, still replace a refusal: they are new messages. A status with a warning
that is no refusal is still replaced by the readout.

**Cost to change later:** one condition in `state_import_run.rs`.
