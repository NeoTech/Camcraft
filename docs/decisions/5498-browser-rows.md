## #5498 - Browser rows: a fixed state column, the Machine warning, the setup hint

**Decided**
- The state word and glyph of an operation row come from `OperationState` (#5488) through `row_tag` and `row_state_glyph`. They are drawn in a column at the right edge of the row (`tree_state.rs`). The name and suffix are cut to the room that is left; the column never is.
- Words: `current`, `never`, `stale`, `review`, `refused` (post refused), `blocked`. `failed` and a run time wait for #4480 and #4444: the component draws nothing for a state that does not exist.
- The kind word left the row. The kind (and the reason of a blocked row) rides the hover text of the row.
- Ink: `never` and `current` use the dim text ink, all other words the warn ink. There is no green "ok" token in the theme, and the word and glyph carry the meaning. A status ink for "current" stays with #4485.
- The old status badge over the operation icon stays for now (it has its own test). It is a second glyph for the same state; its removal is a follow-up for the same column.
- Machine row: "not set" with a warning glyph in the warn ink when the setup has no machine at all. The click already opens the machine page.
- The setup hint shows while the program has no operation. revD shows it with operations present; a hint that stays forever costs room on a small screen, so it is shown only while it helps.

**Dropped**: a column of equal width for every row (a right-aligned column is enough and costs no measure pass); a green ink for "current" (needs a new theme token).
**Cost to change**: small. One module (`tree_state.rs`), the mapping functions in `browser_tree.rs`.
