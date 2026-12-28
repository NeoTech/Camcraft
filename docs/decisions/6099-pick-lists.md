## #6099 - Keep Clear in reach for long pick lists

**Decision.** Clear stands beside the button that fills the list: beside Select
all above the Geometry picks, beside Detect holes above the hole list, beside
Pick protected in Do not touch, and beside Pick a boundary. A list of up to
eight rows is open. A longer list shows its count and one button, "Show all"
or "Fold list". An open long list scrolls in a window of its own. Opening or
folding changes the view only. Clear is one step to undo, through the command
that the list already had. On a page with edits that wait, Clear changes the
draft, and Apply commits it.

A line in the view says what a click picks ("Picking faces for Contour1") and,
where Esc stops the pick, " · Esc to stop". A click that was turned away shows
its reason in the same line for four seconds. The line is paint only and takes
no click.

**Why.** The old Clear stood under the last row, so a long list pushed it out
of reach. Drawing five thousand rows made the page slow.

**Dropped.** The kit arrow for the fold, which needs the card grammar of the
line (not on main); the outline buttons of the Contour (#9532).

**Cost of changing later.** Low: the threshold is one constant
(`layout::pick_list::INLINE`). No project data changes.
