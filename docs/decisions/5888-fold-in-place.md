## #5888 - A folded side card stays at its place as its header strip, like SolidCraft; no pill

**What was decided.** A folded Browser or Properties card no longer turns
into a pill at a corner of the view (#5230). It stays where it was, as the
SolidCraft UI kit's own collapsed card: its header strip (grip, title,
expand arrow) at the top of its column, at the open card's left edge and
width. The arrow opens the card again at the same place and size. The
view takes the column under a side whose cards are all folded and starts
below the strips (`cards::view_room`). The strip keeps the #4245 E2 rule of
#4483: between the title and the arrow it says the open operation
(Properties) and the state as text with a glyph (`fold_header`), clipped at
the arrow; the hover text and the accessible name keep all of it.

**Why.** The issue asks for SolidCraft's behaviour one to one. A read of the
pinned kit (rev 93b055fe) and of the SolidCraft app at its current head
shows that SolidCraft has no pill: a collapsed card keeps its origin and
becomes its header only (panel-layout `geometry.rs` section height limit
and floating origin; ui-kit `panel_runtime/workspace.rs` collapse click and
header paint; reducer `Mutation::Collapse`). So "the SolidCraft position"
is the card's own place, "icon and name" is the kit's header (grip and
title), and the reopen is the kit's own arrow, which restores the stored
size. Using the kit's collapse also removes the random look: the #5230
pill sat at the top left (Browser) or under the view cube (Properties),
and it named the operation instead of the card.

**Considered and dropped.**
- Keep the pill, move it to the card's old corner and add the card name:
  not SolidCraft's behaviour, and the Properties pill would still meet the
  view cube once the view takes the column.
- Keep the column reserved under the strip (the kit geometry alone): the
  view would gain nothing from a fold, and the empty column would take no
  pointer.
- Drop the state line with the pill: it is the #4245 E2 rule (a folded pane
  still says what the user must act on), so it moved onto the strip.
- A per-card icon: the kit header at the pin paints the grip and the title,
  not a panel icon, so SolidCraft shows none there either.

**Not changed.** The Issues card keeps its pill at the lower left (#5503):
it already sits at its own card's place and names itself.

**Cost to change later.** Small: `fold_header` and the collapsed branch of
`view_room` are the whole of it; a pill could come back from git history.
