## #4498 - Menu bar text and groups; #4494 moved settings; #4491 Display menu height

**Decided.**

- The command table gets two optional row fields: `menu_label` (the menu
  row's own text) and `group` (its group in the menu). The menu sorts its
  rows by group, keeps table order inside a group, and draws a separator
  between two groups. Table order stays the ribbon order.
- Menu rows that open a dialog end with "…": "Open…", "Save As…",
  "Import model…", "Post…" and "Settings…". The ribbon keeps its short
  captions ("Model", "Open", "Save As", "Post").
- File groups: New, Open… | Save, Save As… | Import model… | Post… |
  Settings… | Quit. Edit groups: Undo, Redo | Copy, Paste, Delete. View:
  Panels, Theme | Toggle projection.
- The command that makes a toolpath is "Generate" in the ribbon and the
  menu. Its stable id stays `operation.run`, so saved pins and tests keep
  their key.
- #4494: "Show origin names" goes to Graphics, "Import tool holders" to a
  new "Tools and import" section, "Offline only" to a new "AI" section.
  Each keeps its old setter and its old key in `view.json` / `prefs.json`.
  Each old place shows a link "<setting>: in Settings…" that opens the
  window on the section. The Graphics reset also turns the origin names on.
- #4491: the Display menu's rows go in a vertical scroll area whose height
  is the room above the Display button. The menu therefore never moves
  down over its button.

**Why.** The desktop menu convention, the status words of #4245, and the
settings design on #3025. The scroll area is the smallest change that
keeps the menu above its button at any window height.

**Dropped.**

- View ▸ Panels and View ▸ Theme as submenus (#4498 item 1). They wait for
  the window-chrome PR, which draws the menu bar as the app bar.
- A two-column Display menu: it changes the menu's look at all sizes.
- A separate id `operation.generate`: it changes a stable id for no gain.

**Cost to change.** Small: the groups and texts are table data; the
scroll area is one wrapper in `display_menu.rs`.
