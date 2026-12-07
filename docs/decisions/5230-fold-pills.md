## #5230 - Folded cards show as pills (revD slice 4)

**Decided.**
- A folded side pane (Browser, Properties) shows as a pill at its own top
  corner of the view. The Browser pill is at the top left. The Properties
  pill is at the top right, under the view cube, so it never covers the
  cube. Pills on the same side stack down. One pill takes at most 40 % of
  the view width, so the two corners never meet. A part that does not fit
  is clipped; the tooltip keeps all of it.
- The pill keeps the chip's accessible name (`Unfold <title>`, role
  Button). The Browser pill says its title and the state line of #4483 as
  text with a glyph (`fold_state`). The Properties pill says the open
  operation and its state, without the pane title (revD: "2D Contour1 |
  never"); the title stays in the accessible name and the tooltip.
- revD edge strip and tab bar (changed after the first draft). While each
  folded pane has its pill, the fold law holds the split at fraction 0
  (Browser) or 1 (Properties). The folded leaf is then empty and egui_dock
  draws nothing for it: no strip, no fold arrow. The view takes the room.
  While a side pane is folded, the view's leaf has its tab bar hidden
  (egui_dock `hidable_tab_bars`, the dock style sizes the "show tab bar"
  triangle to nothing), so no "Viewport" tab bar shows. The fold state
  still rides the saved panel setups; a fold of the dock's own arrow still
  works on an open pane.
- What stays, and why. (1) The view's leaf still sits half a card gap
  (3 pt) off the window margin at a folded side, because egui_dock lays a
  split out with a separator of that width; revD has 0. (2) The tab bar of
  the view is hidden only while a side pane is folded; with the panes
  open the "Viewport" tab bar stays (revD hides it; that is slice 3b,
  the panel-layout engine move, #5229). (3) While a side pane is folded the dock's whole tab context menu (Eject, Close tab) is off, because the dock offers its "Hide tab bar" item only together with the flag the fold law sets, and a menu item that does nothing must not show. The tab's own X and a drag still close and move a tab. With the panes open the flag is off and the menu is as before (pinned by `the_dock_hide_tab_bar_item_is_never_offered`). (4) The view's top corners are square while its bar is hidden.
- The fold stays view state, not a command. A click on the pill unfolds
  the pane and adds nothing to the pending queue or the history. Reason:
  #4483 decided folds are view state (`layout/fold.rs`, pinned by
  `assert_no_commands`), and the issue says "View state stays view
  state". The dispatch brief asked for "one undoable command"; the code
  had no fold command to keep, and a new one would change #4483. Left for
  the maintainer if he wants fold in the undo history.
- When the view has no room for a pill (a very small window), the pane
  keeps its #4483 chip in a strip held at `CHIP_WIDTH`, so the unfold
  button never goes. The fold law reads the result of the last frame's
  pill draw to choose between the two (`Workspace::pills_fit`).
- The pill draw is in `camcraft-ui-kit` (`pill.rs`, plain rects and text);
  the dock and state reads are in `crates/ui` (`workspace/fold_pill.rs`). Kept
  apart from the floating frame of slice 3 (#5228), which moves the fold
  state onto the workspace seam later.

**Dropped.**
- The Issues pill: there is no Issues card yet (slice 10 of the roadmap).
- Pills at the bottom corners: the viewport control ribbon is there.
- A fold command with undo: see above.
