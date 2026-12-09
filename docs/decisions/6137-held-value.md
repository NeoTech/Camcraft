## #6137 - Recipes tab states the held value (feed or chip load)

**Decided.** The Recipes tab has a "Hold: Feed / Chip load" choice. Hold
feed (the default) keeps the stored feed when the user edits the spindle
rpm or the flute count; the chip load follows. Hold chip load keeps
fz = F / (n x z) and the feed follows (F = fz x z x n). A line under the
choice names the held and the derived value after each edit. A result
that cannot be derived (no flute count, rpm not above zero, no chip load
before the edit), or is not finite or is below zero, or is over a stated
limit, is refused by name: the edit is put back, nothing is clamped. No
edit changes the choice.

**Why.** The old tab kept the feed as a side effect and said nothing.
Only the user's click changes the held value, so it is never swapped
silently.

**Undo.** The choice and the edits write the window's draft, as every
other tab number does. The editor's one Apply lands them as one
`ChangeTool` undo step; Cancel drops them. The choice is a window state,
not document data, so it is not a command of its own.

**Refusal text.** A refused edit shows its reason as the one short line
of the editor (the typing-error exception of the UI owner rules), not on
the Issues card: it is a typing error in an editor, not a document item.

**Limits.** The tool data has no max rpm, max feed or max chip load for a
rotating tool, so `Limits::default()` has none and only the finite and
zero-or-more checks run. The limit checks are pinned with limits passed
in; filling them from tool and material data is left (issue stays open).

**Dropped.** A "stale" mark on every value (the line is shown only while
its row still stands, else the plain rule reads in its place); high-feed
mill rules and tool snapshots (not in this PR).
