## #3933 - a spiral break marks the kernel Offset rings operation incomplete

Maintainer decision, 2026-11-29 (taken on his behalf while he was away,
from the recommendation that he saw with the three options; recorded on
#3933 and in the away orders). He can change it.

**What was decided**

- A break of the Offset rings spiral (`SPIRAL_BREAK`, PR #4573) makes the
  load stage verdict `Verdict::Incomplete`. It is no longer `Done` with a
  status note.
- Each break is one gap of that verdict: `Gap::named(Stage::Load, at,
  SPIRAL_BREAK)`. A named gap has a finite place, a reason and no area.
  An uncut-area gap (`Gap::new`) stays as it was, with `why() == None`.
- The status note with the break count and the first place stays.
- A fallback of the done verdict stays named, as a note of the
  incomplete verdict (`Verdict::with_fallback`).
- The 2D Pocket on the kernel treats the incomplete verdict as it treats
  every incomplete verdict today: it does not post the level. It returns
  `GenError::At` with `KERNEL_POCKET_NOT_AS_ASKED`, the gap count, the
  place and the break reason, at the level's Z. The app shows that error
  on the operation, and nothing is posted (`Verdict::postable` is false).

**Why**

- AGENTS.md Prime Directive: "If an operation can only be computed in
  part, mark it incomplete". The maintainer asked for one continuous
  spiral (2026-11-28). A broken spiral is not that path, so it is not
  done.
- The kernel already has one incomplete state (`Verdict::Incomplete`, set
  by the guide stage in `guide/cover.rs`). Its path to the app is the
  motion refusal in `kernel_pocket.rs`. The break uses the same state and
  the same path, so no new state goes into the app, the project file or
  the post.
- A named gap, not an invented area: a break leaves no uncut area (the
  next ring is cut as a cut of its own). An area would be a false
  reading. `Gap::new` keeps its law (a positive area), and `Gap::named`
  has its own law (a reason that is not blank).

**Dropped**

- A status note only (the state of PR #4573): the operation posts as
  done, and the break is easy to miss.
- A refusal by the planner (`Verdict::Refused`): it discards the plan.
  The incomplete verdict keeps the plan, so a later change can show it.
- A new app state "incomplete but shown" (the toolpath stays on screen
  and a blocking `Warning` holds the post, as `Warning::RestUnjudged`
  does): no such operation state exists for the kernel route. It needs a
  new `Warning` kind in `camcraft-sim`, the generate path and the posting
  gate. That is more than this issue. Today the user sees the refusal
  text with the place, and no path.

**Cost to change later**

- To show the incomplete path on screen, change only the gap check in
  `pocket_kernel_plans` (motion). The kernel verdict stays as it is.
- Readings on this tree (tool radius 4, step 2, closed pocket, Inside):
  the spiral breaks on a T pocket (load 0.25 and 0.1), a kite (0.1) and a
  60 x 30 rectangle (0.1). It does not break on a 40 mm square, an L, a
  U, a triangle or a wedge at the loads 0.1, 0.25 and 0.4. So with this
  decision, these breaking cases are refused as incomplete on the kernel
  route. The default planner is still the old one, so no user sees it
  yet.
