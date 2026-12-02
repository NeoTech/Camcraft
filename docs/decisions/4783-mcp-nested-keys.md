## #4783 - MCP tools refuse unknown nested keys; a refused post changes nothing

**What was decided**

1. The dispatch (`mcp::tools::call`) refuses a nested key that the tool's
   schema does not list (`mcp::nested_keys::unlisted`). A nested object
   schema that lists `properties` is closed, unless it states
   `additionalProperties`. A tool that states it refuses an unknown key
   with its own text, and its tests pin that text (`set_vise`,
   `set_mod_jaw`, `set_wcs_from_features`). A schema without `properties`
   (a free patch such as `params`) stays open: its reader checks it.
   Lists follow `items`. This closes the `add_hole_pattern` objects
   (line, grid, circle, spot) and the `set_stock` objects (`angles_deg`,
   box, cylinder) with one rule, and each later tool that lists its
   nested keys.
2. A free patch (`edit_operation` / `add_operation` params, `edit_tool`
   patch) is checked inside its lists by `mcp::nested_keys::in_lists`,
   after `lost`. A key of a list item that the typed round-trip did
   not write back is probed: the reader gets the same patch with a
   string, a number, a boolean, a list and an object at that key. A known
   field has one type, so it refuses one probe. A key that takes all five
   is unknown and is refused by its path (`cutting_data[0].step_over`).
3. `post` with `between_setups` applies the post-options command, posts,
   and takes the command back. It goes on the undo history only when the
   post was not refused. A refused post leaves the options, the undo
   stack and the redo stack as they were.
4. `set_stock` refuses an `angles_deg` that is not an object.
5. Two functions moved without a change, so that no file over 400 lines
   grows: the `post` tool from `mcp/tools.rs` to `mcp/post_tools.rs`, and
   `lost` from `mcp/edit.rs` to `mcp/nested_keys.rs`.

**Why**

- The dispatch already refused unknown top-level arguments from the
  schema. The nested rule is the same law one level down, so no tool
  needs its own key list.
- The probe tells an unknown key from a known key that the file format
  does not write at its default (`reverse: false` of a chain override).
  A plain comparison with the read-back value refuses those legal
  patches.
- The apply / post / invert order leaves no trace of a refused post. An
  `undo` after the refusal leaves a redo step and clears the redo stack.

**Considered and dropped**

- `#[serde(deny_unknown_fields)]` on `ChainOverrideDto`, `CuttingRowDto`
  and each other nested DTO. These types are the project file format. An
  older build then refuses a newer file that has an additive key, and
  each new nested DTO must remember the attribute.
- A plain walk of `lost` into arrays by index. It refuses a known key at
  its unwritten default and a list that the reader reorders or shortens.
- A cache of probe results for each list. Items of one list can be
  different variants, so a key known in one item is not known in each.
- Validating the between-setups choice before the write. The refusal
  comes from the whole post (the program checks, the verification gate,
  the script), so a pre-check repeats the post.
- A key list in each tool function (`pattern()`, `stock_turn`). The
  schema guard makes it a second copy of the schema.
- The dispatch rule also for a nested schema that states
  `additionalProperties: false`. Those tools refuse by name already. The
  rule changed only their refusal text and broke four pins.

**Cost to change later**

- A tool that reads a nested key must list it in its schema. A missing
  key is refused at dispatch. `set_tool_cutter_params` now refuses
  `params.rpm` with the dispatch text, and its test pins that text.
- The probe costs one typed read for each known list key that is not
  written back, and five for the unknown key that is refused.
