## #4498 - The menu bar is the revD set, from the command table

**Decided.** The menus are File, Edit, View, Operations, Window, Help (the
revD mockups). Each table command is on exactly one menu (the table's
`menu` field), none was removed, and no shortcut changed.

| Menu | Rows |
|---|---|
| File | New, Open…, Save, Save As…, Import model…, Post…, Settings…, Quit (as before) |
| Edit | Undo, Redo, Copy, Paste, Delete (as before) |
| View | Panels (submenu), Theme (submenu), then Frame, Toggle projection |
| Operations | Setups, Stock, Origin; separator; one submenu for each catalog section, Generate; separator; Simulate, Paths, Deviate |
| Window | Tools (the tool library) |
| Help | Tips, User guide (also under the kit's Help button) |

**User decision (4 Dec 2026).** The first draft put Setups, Stock, Origin,
Tools, Paths, Simulate and Deviate under Window. The user, who owns the UI
direction, set the mapping: Operations lists Setups, Stock and Origin first,
then a separator, the section submenus and Generate, then a separator and
Simulate, Paths, Deviate; Window lists only Tools and the pane and page
switches; Frame stays under View. Reason: setup work sits next to the
operations, and Simulate, Paths and Deviate act on generated toolpaths. The
ribbon keeps its order (Paths, Simulate, Deviate), so the menu uses a small
`order` field of the row for its own order. Nothing else moved: no command
was added or dropped, and no shortcut changed.

**Why.** revD names these six menus. The old Setup and Inspect menus held
the pages and views; Frame
fits the view, so it is a View row. View > Panels and View > Theme are
submenus (the issue's item 1) that show the rows of the ribbon's View and
Theme doors and file the same layout requests and commands. The "…" rule
holds for them: "Panel setups…" and "Browse…" open a dialog, nothing else
ends with it.

**Dropped.** Help has no table row: Tips and User guide are not commands
today, so Help draws them from one shared function (no new `Cmd`). The
ribbon's View and Theme doors stay as they were. Panels and Theme in the
View menu do not open those ribbon popups any more.

**Cost to change.** Move a row by editing its `menu`, `group` and `order` in
`panes/table.rs`; the tests name the set and the order.
