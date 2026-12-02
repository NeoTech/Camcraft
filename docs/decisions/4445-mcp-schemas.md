## #4445 - `camcraft-cli mcp --schemas` and MCP output schemas

**Decided.** `camcraft-cli mcp --schemas` prints one JSON document and
exits 0. The document has `server`, `version`, `protocolVersion` and
`tools`. `tools` is exactly the `tools/list` reply: each row has `name`,
`description`, `inputSchema` and, for a tool with a fixed answer,
`outputSchema`. Three tools get an output schema now: `undo`, `redo` and
`get_selection`. Their schemas list each field, mark each as required,
and set `additionalProperties: false`.

**Why.**
- The word is the flag `--schemas` under the existing `mcp` lane. The
  issue names this form first, and the `mcp` lane already prints the
  other generated agent docs (`reference`, `prompt`). One new lane
  (`commands`) would add a second home for the same table.
- The printed rows come from the same `tools::list()` as `tools/list`.
  The list and the printout cannot drift, and the pin compares them.
- The output schema is in a name table (`mcp/output_schemas.rs`), not a
  new field of `Tool`. A new field would touch each `Tool` row in about 50
  files and conflict with most open MCP PRs. The table keeps
  `tools.rs` (already over 400 lines) from growing: `list()` moved its
  row builder into the new module.
- Only tools whose answer has a fixed shape get a schema. The MCP
  specification (2025-06-18) says that `structuredContent` must conform
  to a given `outputSchema`. A wrong schema is worse than no schema. The
  pin `output_schemas_describe_the_real_answers` calls each listed tool
  and checks its real answer against its schema.
- The schema check in the pin is structural (known keywords, keyword
  types, subschemas, `required` names listed in `properties`). It uses
  no new dependency: a JSON Schema crate would need the maintainer's
  decision (a new dependency).

**Dropped.**
- `camcraft-cli commands --schemas`: a second lane for the same data.
- An `output: Option<fn() -> Value>` field on `Tool`: wide churn, see
  above.
- Output schemas for the tools whose answer depends on the document or
  the arguments (`get_job`, `verify`, `post` and others). Each can join
  the table later, with a row in the conformity pin.

**Cost to change later.** Low. A new output schema is one arm in
`output_schemas::of` and one call in the pin. Moving to a `Tool` field
is a mechanical change of the table rows.
