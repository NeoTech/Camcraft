## #5887 - A failed generation is told once, in the Issues card

**Decided.** A stored failure (`Word::Failed`) opens the Issues card at the
operation's row and marks the row (view state in `State::issues_view`, taken
by the dock's `settle`, no command). The Properties band reads "Failed ·
see Issues" (plus the note on an older path). The status bar reads "generation
of <op> failed - see Issues". The Browser "failed" word wears the refusal
ink of the live palette (`TextInks.error`, the Issues card's own ink) and a
click on it selects the operation and opens the card at its row.

**Why.** The user saw the same reason in three places. The Issues card is
the one place that lists every open issue, so it keeps the reason.

**Kept on purpose.** A failure that was not stored (the inputs moved while a
staged run was out, or the operation is gone) has no Issues row, so the
status bar keeps its whole text: a refusal never becomes invisible (Prime
Directive). The viewport marker and ghost of the refusal are unchanged.
The card opens by a layout change only; it touches no egui focus, so a text
field being typed in keeps it.

**Dropped.** A new "danger" token in the kit: the refusal ink already
exists as `TextInks.error` (colour-vision aware) and the Issues card uses
it, so the word and the card agree. Colouring the blocked and refused words
too: the issue names "failed" only.

**Cost to change.** Small: one status string, one band string, one `Tone`
variant.
