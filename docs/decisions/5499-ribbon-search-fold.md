## #5499 - Ribbon command search and Fold / Open (revD slice 7a)

**Decided.**
- The command search lists the commands of the tabs of the document's machine mode (`tabs_for`, `tab_plan`), each once, in tab order, and then each row of the command table (#4484) that no tab holds (Settings, Quit, Copy, Paste, Toggle projection), with its menu path ("File › Settings…"). It finds a command by its name, its tab, its group, its operation kind label and section, and the words of its command table row (id, menu text, menu). Rank: name starts with the text, a word of the name starts with it, the name holds it, then the other words. At most 8 rows.
- A row runs through `run_direct`: the command path of the button, except that Model and Open go straight to their file dialog (their recent-files list hangs under a button that the active tab may not show).
- A disabled command is listed disabled. The row shows the reason of its button (`disabled_reason`, the browser refusal, or the Create tip) where a live row shows its place. Enter on it runs nothing and writes the reason on the status line.
- The field and the rows are the kit's `CommandSearch::field`, `CommandSearch::sheet` and `MenuItem::search_row`. They take plain data, so no CamCraft field is drawn.
- `S` with no widget focused opens the search; its key event and text event are dropped, so the letter does not land in the field. Esc clears and closes. Focus that leaves the field closes it, unless the pointer is over the list.
- Fold keeps the tab row; the panel height is `ribbon_panel_h_for(.., folded)` (tab row and gaps), so the view gains the command row. The fold state is `RibbonView::folded`: view state, kept in the user's view preferences (`camcraft_app::view::ViewPrefs::ribbon_folded`, the per-user view file next to the UI scale). It is written when Fold or Open is pressed and read at start; a file without the key starts open.

**Why.** A user must find a command without knowing its tab. The kit already has the field, so the slice reuses it. A folded ribbon gives the view room, as in revD-3.

**Dropped.**
- A search of the menu bar's submenus of operation kinds as separate rows: each kind is already a command of its section tab, and its table words (menu title) find it.

**Cost to change.** The ranking and the entries are one file (`panes/ribbon_search.rs`). The fold key is one field of `ViewPrefs`, one read in `load_view_from` and one write in `persist_view`.
