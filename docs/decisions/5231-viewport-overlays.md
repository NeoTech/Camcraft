## #5231 - Viewport overlays (revD slice 5)

**What was decided.**
- The Display pill is the existing bottom ribbon, a kit card with revD's corner radius (8), and a
  `Toolbar` node named "Display pill". It keeps all thirteen buttons, in
  the same order and with the same effects. The Display menu button still
  flips `display_menu_open`, as before.
- The hint line sits centred under the pill, in an 18 px row. The pill moves
  up by 14 px to make that row. The text is now "Left pick, drag orbit,
  middle pan, wheel zoom, F fit all". It is always shown. While a drag runs,
  it shows the mode word ("orbit", "pan", "zoom"), as the old corner legend
  did. The old bottom-right legend is gone.
- The heights key card sits at the top-left of the view, 20 px from the
  top, as revD-1 and revD-2. It is a card in the theme's own tokens
  (`ink_alt`, `border`, `text`, `text_dim`): dark on the dark theme, light
  on the light theme. The title is in capitals ("HEIGHTS - 2D CONTOUR1").
  Each row has a line sample in the plane's colour, the plane's name at the
  left, and its value with the document unit ("mm" or "in") in a
  right-aligned column. If it would meet the view cube or the Display
  pill, it is not drawn.
- Position (user, 4 Dec): the first head kept 38 px (inset 8, height 24,
  gap 6) for a folded-pane pill of slice 4 (#5230). That slice is not in
  this branch's base, so no pill can sit there now, and revD-1/2 (panes
  open, no pill) show about 20 px. So the card uses 20 px with no pill.
  Update (4 Dec, this PR stacked on #5230): with the Browser folded to its
  pill, the card starts `PILL_GAP` (6) below that pill's bottom edge, so
  the two never overlap. The pill's place comes from the workspace seam,
  not from copied numbers: `fold_pill::pills` writes the bottom of the
  rect it drew into `State::left_pill_bottom`, and
  `fold_pill::below_left_pill` turns it into the card's top. The value
  is one frame old (the card paints inside the dock, the pill after it);
  `pills` asks for a repaint when it changes. Dropped: a second geometry
  in `heights_key` (it would drift from the pill); reading the dock in the
  viewport tab (the dock is borrowed there).
- The Display button of the pill is wide (74 px) and shows the word
  "Display" and a caret after its icon, as revD. All thirteen buttons stay.
  The pill is 48 px wider.
- The in-scene corner tags of the height planes stay. They say where each
  plane is; the card says what each colour means.

**Why.** The issue asks for no change to the commands behind the buttons.
Nine of the thirteen buttons (pick-through, Move, Rotate, projection,
orbit/pan/zoom, axes) have no other home in the view yet. To remove them
from the pill would remove functions. All overlays are view state, so no
command is needed (root AGENTS.md, "Everything Is a Command").

**Dropped.**
- A pill with only the Display menu and four view buttons. This needs a new
  home for the other nine buttons first (a follow-up when revD gives one).
- Dash patterns for the plane lines (gap analysis item C). The scene draws
  solid lines, so the key draws solid samples to match.
- A cache for the key rows. `interact::height_planes` already runs each
  frame for the in-scene tags (`overlay_labels`); the card adds one more
  call, named `ui/viewport.heights_key` for the frame-cost probe. A shared
  cache for the two readers is a follow-up.

**Cost to change later.** Low. The pill radius is `viewport_bar::pill_radius` (8),
the hint row is `viewport_bar::HINT_ROW`, and the card is one module
(`egui_app/heights_key.rs`). The card's top is `fold_pill::below_left_pill`; `TOP_INSET` is the open-layout value.

Display pill: matches revD - opaque kit card ground (`ink.bar`, panel ground) and a 1 px border rim, as the revD-1/2 crops show; but the corners were round ends (radius = half the height) and revD has small corners (about 8 px). Changed to radius 8 (`BAR_RADIUS`) always, so the pill matches revD. No colour literal was added. Dropped: round ends (the mockup does not show them).
