## #5503 - The Issues card under the view, its fix buttons and the Issues pill

Agent: qsmits-wkr-5503 (Opus issue worker), unattended.

**What was decided**

- The Issues card is a panel of the panel host (`Tab::Issues`, kind
  `camcraft.issues`) in the bottom zone, 172 pt high (the card header, its
  tab row and three rows). Its body scrolls in the card like each other
  card.
- The host's bottom row is full width: the side columns end above it
  (`solidcraft-panel-layout`, `allocate_layout`: the side columns get the
  height less the bottom row). No setting of the host puts a bottom card
  between full-height side cards, as revD draws it. So the open Issues
  card spans the window under the three top cards (its width bound is the
  window's, not the side cards' 900 pt). Putting it between the columns
  needs a change in the SolidCraft kit, not in this repository.
- **The default layout starts with the Issues card closed, and a closed
  card shows as its pill** (revD-3). `places::default_layout` does not open
  `Tab::Issues` at all; `issues_fold::is_pilled` treats closed and folded
  alike, so the pill stands. One click on the pill opens the card (revD-1).
  Open, the bottom row takes 172 pt from the Browser and the Properties card at 768 pt: the
  Properties pages, the Machines pane and the AI Chat lost their lower
  controls (60 UI tests failed on a default-open layout, against one on
  the base, mostly controls clipped out of the shorter cards; the UX
  review of 4 Dec, finding 1, asks for the Properties page to fit). The
  pill always shows the counts as text with a glyph, so the failed and
  stale work stays on the screen. To start open, add a
  section for `Tab::Issues` (bottom zone, `engine::ISSUES_HEIGHT`) to
  `places::default_layout`, the way it builds the Browser and Properties
  cards; the maintainer can choose it. A saved layout keeps what it was
  saved with: a layout saved with the card open loads it open; a layout
  saved with the card closed or folded (a folded card leaves the engine,
  so it saves as closed), and each layout saved before this change, loads
  it as the pill.
- The rows read the one derived operation state of #5488
  (`OperationState`), the source of the Browser rows, the Browser pill and
  the Properties band:
  - `Blocked` (the tool law refuses) is a **failed** row with "Choose tool"
    (opens the operation page, where its Tool row is).
  - `PostRefused` is a **failed** row with "Open" (the page lists the
    warnings that stop the post).
  - `Stale` is a **stale** row with "Regenerate" (the existing
    `CommandKind::GenerateOperation` through `State::generate_operation`,
    the same call as the page's Generate).
  - `Review` with warnings is a **review** row; with entry notes only, a
    **note** row. Both have "Open".
  - A setup without a machine is a **note** row with "Choose machine" (opens
    that setup's Machine page).
  - A standing "Post refused" window is a **failed** row with "Show" (brings
    the window to the front). An edit does not lift it; the row adds "The
    document has changed since."
- A never generated operation is no row: generating it is the next step of
  the work, not an issue, and revD shows "never" in the Browser but no
  Issues row for it. The pill's failed and stale counts therefore match the
  Browser pill (failed = blocked + post refused operations), and its "not
  generated" count has no Issues twin.
- **A standing "Post refused" window is its own item on the pill**, counted
  as "refused", not as one more failed operation. Its row is still a failed
  row (error ink, band, first in the list). So the "failed" count of the
  two pills agrees with or without the window, and the Issues pill adds
  "1 refused" while it stands. It is never dropped from the pill: the
  refusal stays on the screen with the card folded or closed. The test
  `the_counts_match_the_browser_pill` pins both cases.
- Only a failed row wraps its whole cause. The cause of a stale, review or
  note row is cut to one line (it truncates), with the whole text on hover;
  the level word and the fix button are never clipped.
- The levels show as a glyph and a word ("failed", "stale", "review",
  "note"), never as a colour alone. A failed row has the error ink and an
  error band (the status strip's alert band, #192). The inks come from the
  colour-vision palette and the theme tokens, no literals.
- The card folds to the Issues pill at the lower left of the view (the
  kit's pill, `fold_pill`, with "Unfold Issues" as its name). The kit's
  collapse button **and** the card's close both fold it: the card leaves
  the engine (which remembers its place) and the pill stands. So the
  counts of failed and stale work never leave the screen, and a refusal
  cannot hide behind a closed card (Prime Directive: refusals stay
  visible). A setup saved before this change loads without the card, so
  it shows as the pill; a setup saved with the card open keeps it open.
- The fix buttons add no command: each runs an existing command or opens
  an existing page (`actions::target`). The fold is view state.
- The card's tab row has one tab, "Issues N", from the enum `CardTab`;
  #5504 adds Jobs and Checks there.
- The #5491 stop-gap (a click on the status line opened the whole message
  in a popup) is removed, as its issue said. The strip keeps one line, its
  hover text and "Copy message". Its test went with it; the new
  tests of `tests/issues_card.rs` keep the `#[test]` count up.

**Why**

The user wants one place for what is wrong (the info and error window in
the middle bottom, the top item of the next cut). revD (`revD-1`,
`revD-3`) draws it as this card and this pill. Reading `OperationState`
keeps one truth for every surface (#5488).

**Dropped**

- A stock-not-set row: its fix needs the setup to be active first (the
  Browser's private `focus`); left for a follow-up with #5504's Checks.
- Counting every warning on the pill (as the Browser pill does): the pill
  counts rows, so "1 to review" is one operation with warnings, and the
  row says how many.
- A separate glyph for each count on the pill (revD): the kit pill paints
  one state glyph; the counts are words.
- A pill for the closed card only (the close as a real close): it would
  let the counts leave the screen.
- An open card by default (revD-1): see above; it costs the side cards
  their height on a 768 pt screen with this host.
- Opening the card by itself when a new failed row appears: a layout
  change the user did not ask for; left as an option for #5504.

**Cost to change later**

Small. The rows are one function (`issues_card::rows::collect`); a new
cause is one arm. The fold is one file (`workspace/issues_fold.rs`).

**Known limits (pre-review of 12cbe20, nits kept as they are)**

- Pre-review nit 3: in a very small window the pill has no room (`fold_pill` returns none, as the Browser pill's `pills_fit`), so the counts, "refused" among them, are off screen. Same limit as the Browser pill.
- Pre-review nit 4: if Issues is a tab in another card and that card is collapsed, `is_pilled` is true while the section is still in the engine, so the kit's collapsed card and the pill both show. Both show the counts; cosmetic only.
- Pre-review nit 5: the card body scrolls (the engine's ScrollArea) and the card is 172 pt high. Failed rows sort first and the tab number counts all rows, so no failure is dropped, but a later failed row can be below the fold.
- Pre-review should-fix 1: a refusal row keeps the whole reason (its lines joined with a space, wrapped), not the first line.
