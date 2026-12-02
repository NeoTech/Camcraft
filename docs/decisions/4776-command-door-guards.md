## #4776 - Check post and operation edits at their command constructors

**What was decided.** A document post-script replacement shares normalization
and validation with the standalone command and reports an unchanged map
separately from an invalid map. The standalone Do not touch command
refuses an unchanged edit. MCP returns success with the current operation
status and skips the command, preserving the generation stamp and undo history.

**Why.** Each command can check the proposed state before applying it. A pick
can change the slot's width, and a pasted operation may arrive with a
different tool, so both constructors call the existing slot-fit check after
they have the values they will store.

The slot command paths are covered by these regression cases.

| Command | Case |
| --- | --- |
| `CreateOperation` | `slot_tool_fit::a_wide_tool_on_a_slot_is_refused_at_create` |
| `PasteOperation` | `slot_tool_fit::a_wide_tool_on_a_slot_is_refused_at_paste` |
| `SetOperationGeometry` | `slot_picks::a_geometry_pick_narrower_than_the_slot_tool_is_refused` |
| `EditOperationParams` | `mcp::slot_tool_fit::edit_operation_refuses_a_slot_width_below_the_tool_without_mutation` |
| `EditOperationLinks` | `slot_tool_fit::a_wide_tool_on_a_slot_is_refused_at_set_tool_and_changes_nothing` |
| `ChangeOperationKind` | `slot_tool_fit::a_change_of_kind_to_slot_holds_the_ops_own_tool` |

**Considered and dropped.** A shared operation validator would have to
preserve when each edit checks fit. For example, a width or wall-stock edit
checks the cutter while a feed-only edit can still open and modify an older
operation. The existing slot-fit check already owns the rule and its refusal
text. A change to that rule goes there once, and the command tests cover when
it applies.
