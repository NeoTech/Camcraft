## #4738 - A masked 3D Pocket keeps the "too narrow" reason

**What was decided.** A new function `machining3d::masked_empty` (crate
`camcraft-motion`, `machining3d/empty_reason.rs`) selects the text of an
empty result. When operations ahead in the program cut first, an empty
result reads "nothing left to cut - the operations ahead in the program
already machined this area", as before. The exception is the ladder's
"the open area is too narrow for the ... tool" reason: it stays. The 3D
Pocket arm and the Multi-Axis Rough arm of `run_job_arms` call the
function. The two arms had the same replacement.

**Why.** The ladder gives the "too narrow" reason only when the erosion
by the tool radius plus the stock to leave empties a level, and no level
was emptied by the mask (`too_narrow && !masked_empty`). Thus the mask is
not the cause, and the "operations ahead" text sends the user to the
wrong place. The function is in `camcraft-motion` because it works only
on a `GenError`: `app` holds the document, nothing else.

**Considered and dropped.**

- A new `GenError` variant for "too narrow". It is the cleaner type, but
  each `match` on `GenError` in five crates must then handle it. That is
  more than this defect needs.
- A shared constant used by `ladder.rs` for its message. PR #4774 changes
  the same lines of `ladder.rs`. The function reads the words instead, and
  `pocket_refusal::a_mask_keeps_the_too_narrow_reason` runs the real ladder
  through it. If the ladder's words change, that test fails.
- A change of the "operations ahead" text for the other empty results
  (for example a model that fills the pocket behind a mask). The issue
  does not ask for it, and `a_redundant_duplicate_refuses_rather_than_cutting_air`
  pins the present text.

**Cost to change later.** Small. One function and two call sites. A
`GenError` variant can replace the text check without a change to the
call sites.
