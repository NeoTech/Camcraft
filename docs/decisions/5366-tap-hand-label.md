## #5366 - The tap editor names the hand, and the hint names the refusal

**What was decided.**

- The checkbox label is `Left-hand tap`. It does not say that posting is
  unavailable.
- The row hint is `a post that does not declare leftHandTapping refuses
  this tap at posting`.
- The tool library has no selected post, so the hint is the same for every
  post. A post that sets `leftHandTapping` (the Haas post) still writes
  the cycle.

**Why.**

- After #5137 the Haas post writes a left-hand tap as G74. The old label
  was false for that post.
- A label that changed with the job's post would be false in the tool
  library, which edits the tool and not a job.

**Dropped.**

- A label that names only the Haas post. The same tool can post on another
  machine, and the library does not know which one.
- Leaving the old label until every built-in post writes a left-hand tap.
  The label would stay false for Haas.

**Cost to change later.** Small. The label and the hint are two strings,
the UI test, and the guide sentence.
