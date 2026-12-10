## #6384 - Classic 2S separation requirement shown when the post is chosen

**Decided.**
- One shared limit: `camcraft_post::agie::separation` (`check`, `required_mm`). The five exports (single
  job, punch quality, group, die opening, round profile) and the desktop check call it. The refusal texts
  are the same bytes as before, so the emitted NC and every refusal are unchanged.
- The desktop reads the option as the post does (`posting::agie::separation_gap`) and names the post's own
  refusal. It reports a gap only when the Classic 2S post is chosen for the setup, an active (not
  suppressed) Wire Contour exists, and the separation is not the length that the job needs: zero for a lone
  open cutoff, 1.0 mm for every other job.
- The Post pane shows only the state word "Needs separation" beside the post label. The reason is a row of
  the Issues card (level Note, like "No machine"), with the fix "Set separation" that opens the setup's Post
  page, where the declared option is. The post gate stays the one binding verdict.
- The gap is computed once for each edit revision (one slot, replaced by the next revision), as the setup
  refusal rows are. Every input is a document command: the post choice, its script options, the operations.

**Why.** The post default is zero, so a closed contour refused only at the post step, and nothing was
written. The user now sees it when the post is chosen.

**Dropped.**
- A new post default of 1.0: that changes posted output for saved jobs and is a post change.
- Level Failed for the row: it would raise the failed count of the pill above the Browser's count, which
  counts operations.
- A message on the post row: the owner rule says state word only; reasons go to the Issues card.

**Cost to change.** The word is one constant (`NEEDS_SEPARATION`); the limits are two constants in one
file. Moving the row to Failed changes one line.
