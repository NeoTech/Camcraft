## #5497 - the Display pill holds Display and four view buttons, and never hides

**Decided (unattended, #5497):**
- The pill holds Display, fit all, toolpaths, iso view and the shaded / wireframe switch (`viewport_bar::PILL_NAVS`), as revD does. The pill has its own rule: a pane width of 254 px or more gives the full pill (206 px); a narrower pane gives the Display button alone (86 px). `viewcube::min_width` counts the compact pill, so the hide rule does not depend on how a host computes the view room. The pill is there down to 128 x 260 px of view room. Below that the HUD gives no room at all.
- The other toggles (Move, Rotate, pick through, Orbit, Pan, Zoom) are rows of a "Tools" group. The group is the first group of the Display menu, and Move and Rotate are its first rows, so they are one menu-open away without a scroll. A press on Move or Rotate closes the menu, because the controls panel stands above the pill where the open menu would cover it. World axes and projection were menu rows already. On a compact pill the four view buttons are rows of a "View buttons" group. Every row calls the button's own `viewport_bar::act`, so each keeps its effect. The gizmo slice (#5508) decides the final place of Move and Rotate.
- The fourth revD button shows a play-style icon. CamCraft has no simulate toggle in the view, so the slot holds the wireframe switch that the old pill had.
- The display-mode group of the Display menu is one kit drop-down (`display_menu::MODE_DROPDOWN`) in place of five radio rows (account owner's choice, 5 Dec). It sets the same `state.display` through the same `DisplayMode::ALL`, and keeps the menu open on a pick. A click in its list does not close the menu (`Popup::is_any_open`). It saves four rows, so the Tools, mode, Look at and View options groups show without a scroll at 1366 x 768; about three rows (the quality presets and the two shading switches) still scroll there. Moving the graphics rows to Settings is #5534.
- The Move / Rotate controls panel is wider than the pill: it grows to 340 px, centred, never past the pane.

**Why:** the 13-button strip hid when the view room was under 446 px (UX review of 2026-12-04, finding 2). A pill that never hides keeps the main view tools in reach on a small window. The tools that a machinist uses less often move into the menu, with the part-moving tools at the top.

**Dropped:**
- The revD play button (a simulate toggle). It needs a new action and a simulate state in the view. A follow-up issue tracks it.
- Wrapping the strip onto two rows (the way of PR #5484). It keeps 13 buttons on screen and does not match revD.
- The five radio rows of the display mode (one drop-down now; it costs one click more to change the mode).
- The Tools group at the end of the menu. It put Move and Rotate below the fold on a low window.

**Cost to change later:** low. The pill is `PILL_NAVS` and the menu groups are one `entries` function. A fourth button of another kind changes `PILL_NAVS`, `FULL_W` and the width tests. Moving a tool back to a button changes `MENU_TOOLS` and `PILL_NAVS`.
