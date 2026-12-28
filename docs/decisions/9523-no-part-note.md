## #9523 - camcraft-sim check: a run with no job says that no part is compared

**Recommended default, taken unattended** (AGENTS.md "Autonomous Work
Law"). The maintainer can overturn each point below.

- **A run with no `--job` has a note:** no part model is given, the cut
  stock is not compared with a part, and no result of the run says that
  the program makes the part or spares it. A run with a job has the note
  of the job, as before, and not this one.
- **A note, not a NOT JUDGED line.** The comparison belongs to no check of
  this command. A NOT JUDGED line would make exit code 0 impossible for
  each run, so the exit code would no longer tell a clean run from an open
  one. This is the reason that the note of a job has
  (`docs/decisions/2588-check-from-job.md`).
- **The note does not depend on the result.** A run that fails and a run
  with a check that did not run have it also.
- **The note is where the notes of a job are:** after the notes of the
  inputs, and before the first line of a check.
- **The note does not name `--job`.** A job gives a part model, and no
  check compares it. A note that names the option would say that a job
  gets the comparison.
- **The help text of exit code 0 says the same:** no check compares the
  cut stock with a part, so exit code 0 does not say that the program
  makes the part or spares it. The guide has a paragraph on it.
- **Not changed:** the result line, the exit codes, and each check. The
  window (`camcraft-sim-window`) lists the findings of the same report, so
  it shows the note.
