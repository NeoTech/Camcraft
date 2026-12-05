## #5500 - The revD ribbon: workflow tabs, groups with their names under the buttons, one card

**Decided (unattended, by the issue worker; the UI owners review it in the PR):**

1. **Workflow tabs from the catalog.** Each machine mode gets the tabs
   Setup, one tab for each catalog section that the machine can run
   (`operation::shown_for`, catalog order), Simulate and Post. Milling
   reads Setup, 2D, 3D, Drill, Multi-axis, Simulate, Post (revD-1). The
   lathe reads Setup, Drill, Turn, Simulate, Post: the catalog order puts
   Drilling before Turning, and the issue gives the lathe order only as an
   example. The chosen tab is view state (`State::ribbon_view`), never
   undoable and never saved. Opening an operation selects the tab of its
   section; a tab that the user picks stays until the next operation opens.
2. **Groups per tab.** Setup: FILE (New, Open, Model, Save, Save As),
   SETUP (Setups, Stock, Origin, Tools), EDIT (Undo, Redo), VIEW (Panels,
   Theme). A section tab: CREATE (the section's kinds, the user's pins
   first), TOOLPATH (Generate, Delete), INSPECT (Paths, Simulate, Frame),
   OUTPUT (Post). Simulate: PLAYBACK (Simulate), STOCK (Deviate, Paths),
   VIEW (Frame). Post: OUTPUT (Post), FILE (Save, Save As). Every command of
   the old one-row ribbon is on a tab; `ribbon_plan` stays the catalogue
   that the menus read and that the test compares against.
3. **Fit law replaces the fold law.** The old ribbon kept each section
   behind its door at every width (M6.2), because one row held every
   section. Now a tab holds one section, so its kinds stand inline
   (revD-1). The cells shrink from `cell_w` to the kit's narrowest button
   (`BUTTON_MIN_WIDTH`, 54). Only when the tab still does not fit does the
   tail of the section fold behind its door, now labelled "More" (its tip
   names the section). Fixed commands never fold. Pins keep their meaning:
   a pinned kind stands first in its section's CREATE group.
4. **The machine-mode switch is a button with a list** at the left of the
   tab row ("Milling" and a down mark), until the machine-mode card of
   #5501 replaces it. A row mounts the mode's machine through the same
   undoable `LoadBuiltinMachine` command.
5. **CamCraft draws the tab row in the kit's form** (the issue's "else"
   branch). The kit's `ribbon::show` draws only kit icon names from its
   own `IconSet` (SVG masters), not CamCraft's PNG icons, so the cells stay
   CamCraft's painted cells. The kit's `ribbon::tabs` draws each tab as a
   plain Button; the Simulate and Post tabs share their words with ribbon
   cells, so the kit row made the AccessKit names ambiguous. CamCraft's row
   uses the kit's metrics (`TAB_ROW_HEIGHT`, `CARD_INSET`, the label in the
   kit's semibold button face plus 24) and its colours
   (`ribbon::tab_style`: the selected tab is the soft accent pill), and
   gives each tab the AccessKit role Tab with its selected state. Simulate
   uses the kit's success ramp (`form_success`, `form_success_fill`), as
   revD-7 shows a green pill.
6. **One card.** The ribbon is one card with the shadow, corner radius
   (`radius_window`) and rim of the Browser and Properties cards, 8 from
   the side edges (the central panel's margin) and 2 above and below.
   revD shows 6 above and 8 below; the 1366 x 768 page law of #5232 (the
   Contour page's Boundary row above its footer) had only 5 points of
   room, so the gaps give way, not the rows. The built-in themes get the
   revD rows: tab row 30 (the kit's `TAB_ROW_HEIGHT`), cell 40 tall and at most 60
   wide (a 20-point glyph over its label; revD's 64-point pitch with the
   4-point gap, inside the kit's 54..76 button widths), the group
   names in an 18-point row right under the cells (the caption face needs
   17.65): an 88-point card, 92 points of panel (88 before). Theme files
   keep the rows that they set. A toggled cell wears the accent rim on its
   tint; the glyph and label stand centred in the cell.
7. **Below a 740-point shell the row of group names folds away.** The
   1280 x 720 page laws (the Machine page buttons fit without scrolling,
   the Model page's Apply in its leaf) had 2 points of room. Under 740
   points the panel drops the group-name row and is 74 points; the tabs,
   the buttons and their labels stay. At revD's 768 the whole card shows.
8. **Tabs that do not fit go behind a "»" door.** The tab row used to
   stop at the first tab that did not fit, so the last tabs (Post first)
   vanished in a narrow window. Now the row keeps the room of a "»"
   button at its end and lists the tabs left out as rows of a menu; a row
   is the act of the tab (it selects it). The keys: Escape closes the
   machine-mode list and the "»" list; Up and Down move through the
   mode rows (the focus starts on the current mode); Left and Right move
   between tabs and select them (a click leaves the focus on the tab).
   Dropped: a scroll of the tab row (a second way to hide tabs).

**Dropped:** the kit's `ribbon::show` with CamCraft SVG masters for every
command (all ribbon icons would need SVG masters first; #661 keeps the PNG
set); a stored machine-mode card (#5501); command search and Fold (#5499);
an overflow menu for the ribbon cells (#5493; the "»" door of item 8 holds tabs only); a Simulate tab with new transport commands (Back,
Forward, Speed, Collisions, Report): they are not commands today, and the
Simulate layout is slice 12 of the revD plan.

**Cost to change later:** the tab list is one function
(`ribbon_tabs::tabs_for`) and the groups one match (`workflow::tab_plan`).
The token values live in `skin::from_solidcraft`.
