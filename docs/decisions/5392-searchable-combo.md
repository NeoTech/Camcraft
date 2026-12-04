## #5392 - searchable combo

- Chosen: one `searchable_combo` in the form seam (`layout/searchable_combo.rs`), an egui `ComboBox` with a filter field at the top of its list, drawn under the kit palette (`kit_scope`). The kit's own dropdown has no search, so the widget is ours.
- Used for: the machine library picker, the holder picker, the cutting-row material lists (`fields::search_combo`), and the tool wizard's source tool and holder lists (`fields::search_combo_owned`).
- Dropped: a search field on short lists (flutes, tool material, tool kind); they stay on the kit dropdown. Other long lists can follow.
- Why: smallest change that meets the issue and keeps accessible names (#1119) via `name_by_row` / `named`.
