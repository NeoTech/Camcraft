## #5232 - Application bar: the kit bar with the CamCraft menus and one document tab

**Chosen:** the menu bar is now SolidCraft's kit application bar
(`solidcraft_ui_kit::app_bar::show`), drawn by
`crates/ui/src/egui_app/panes/app_bar.rs`. The parts:

- The CamCraft logotype (`assets/logo`) and the name "CamCraft" at the left.
- The kit's File button. A click on File opens the table's File menu in an
  egui menu popup. Home (the start page toggle) is drawn by the app after
  the quick actions.
- The quick actions Save, Undo and Redo, drawn by the app. CamCraft
  draws them with its own PNG glyphs (`icon-save`, `icon-undo`,
  `icon-redo`). Their AccessKit names are "Quick Save", "Quick Undo" and
  "Quick Redo", because the ribbon cells keep "Save", "Undo" and "Redo".
- The other five menus (Edit, Setup, Operation, Inspect, View) and one
  document tab in the space that the kit leaves for the document tabs.
  The tab shows the project file name, or "Untitled", with `*` for unsaved
  changes.
- At the right: the Donate pill, the kit's report button, named "Feedback"
  (icon only), Help (a menu with Tips and User guide) and Settings.

Each click goes to the path that it used before. Menu rows and quick
actions run `run_direct`. Home and Settings toggle their view state. Donate
opens the same link through `browser_open`. Feedback opens the existing
Report an issue window. Help is a menu with Tips and User guide. The bar
adds no command.

The bar is 36 points tall with 13 point menu type, as the revD mockup
shows. The menu bar before it was 24 points, and the kit's own title bar is
34. The 12 extra points are given back below the bar, so that no page loses
a row: the cards no longer have a margin above them (the ribbon keeps its
own 4-point bottom gap) and have a 4-point margin below (it was 8; the sides
keep 8), and the operation page keeps 112 points for its action bar (it was
120; the bar needs about 80, with room for an error line). The Machine page
buttons, the Model page and the Boundary row of the 2D Contour and 2D Pocket
pages at 1366x768 keep their places.
`layout_window_app_bar_height_and_boundary_row` pins the height and the
Boundary row; its checks are not loosened. The ribbon tab test reads the
bar height now, because its search for the tab underline had the old bar
height as a literal (60).
Dropped: a smaller ribbon to win the points back (the ribbon is pinned at 88
or more and it changes every page), a bar of the old 24 points (the mockup
shows 36), and kit items of our own size (the kit sets them).

The kit paints the name and the pill label in its semibold face. A context
without that face (a bare test harness) gets the mark and an unlabelled
pill, not a panic.

Order (revD fix, same PR): the left side is the logo and name, the menus
(File from the kit, the others from the app, 13 point type, 28 points
text to text), a divider, the quick actions Save, Undo and Redo, Home and the
document tab. The kit's File button cannot be hidden, so the kit bar keeps
only File at the left (a saved kit layout hides Home and gives the kit no
quick slots); the app draws the rest in the room after File. The right side
is Donate, Feedback, Help, Settings (Settings at the edge, revD).

Home: kept (it is a CamCraft function, the start page). It sits after the
quick actions because revD has no Home; it is the least used left control.
Donate and Feedback: kept, they are CamCraft features revD does not show.
They sit left of Help and Settings, the least prominent spot, so that Help
and Settings keep the revD places at the edge. The Donate ink is the
theme's `on_accent` token.

The tab has a close ×, as revD. With one document per window the × runs the New
command: a clean document becomes a new empty one, and a document with
unsaved changes gets the Discard prompt first (`hold_if_unsaved`), so nothing
is lost without a question. The tab fill is the active-tab ink with the bar's hover wash
over it, because the active-tab ink alone is within a few levels of the bar
ground. A second tab and the "+" are not drawn: CamCraft has one document per
window.

Kept as before, by the rule "kit or assets, else keep ours": the settings
glyph stays a gear (the kit has no sliders glyph), and the logo stays our
PNG at 20 points (neither the kit nor `assets/` has the outlined
rounded-square mark of revD).

The app row (`panes/app_bar_row.rs`) has its own overflow, as the kit has for
its items. When the room between File and the right controls is too small,
the row drops its parts from the right (the tab first, then Home, Redo, Undo,
Save, then the last menus) into a "More" menu. "More" lists the dropped menus
as submenus and the dropped quick actions and Home as rows with the same
commands. Tests: `the_app_bar_keeps_every_control_reachable_at_900_px` and
`..._at_700_px`.

Home, Donate, Settings and Help left the ribbon's top band. The update notice
keeps the band's right end.

**Why:** the issue asks for the kit component, the same commands, a new
place for Home and Donate, and a document tab. The kit bar has one File
button and no slot for more menus, so the other menus go into the tab
space, before the one document tab.

**Findings:**
- The kit paints its glyphs from the host's icon set. A master must be an
  SVG on a 64-unit grid with absolute `M L C Q A Z` paths. The Tabler
  masters in `assets/ui/svg/` use a 24 grid and relative paths, so the kit
  cannot draw them directly. `layout/kit_icons.rs` now has our own 64-grid
  strokes for `home`, `settings`, `help`, `bug_report`, `heart` and
  `close`. The quick actions show that the bar can show CamCraft's PNG
  glyphs in its app-owned slots.
- The kit gives its File button the name "File" and its gear no name. The
  bar sets the AccessKit names "File menu" and "Settings" on the kit's own
  widget ids, the same method that the menu titles use.

**Dropped:**
- Keep egui's menu bar for all six menus inside the bar. The kit's File
  button cannot be hidden, so the bar would show File two times.
- The kit `TabStrip` for one tab. It adds rename, reorder, close and a tab
  menu that one document does not use.
- Keep the Tabler `home` and `heart` PNG slots. Nothing draws them now, and
  each asset in `assets/ui/` must be drawn, so the two slots, their PNG and
  SVG files and their notices are removed.
- Help as one link only (the first head). Kit PR 5 (#5413) gave the bar's
  Help control a menu with Tips and User guide, and removed the Help door
  from the ribbon's top band. The Help control in this bar is now that menu:
  Tips opens the Tips window and User guide opens the user guide folder, the
  same paths that the band door used. No command is added.

**Cost to change later:** small. The bar is one module and its helper.
Another document tab needs the kit `TabStrip`. A new Help row is one more
entry in the Help menu.
