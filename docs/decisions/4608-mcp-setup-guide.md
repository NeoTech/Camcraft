## #4608 - MCP: finish a guided setup in one undo step

- **Chosen:** a new tool `finish_setup_guide` in its own module
  (`crates/app/src/mcp/setup_guide_tools.rs`). It builds a
  `SetupGuideDraft` and calls `SetupGuideDraft::finish`, the same call as
  the guide's Finish button. The validation, the confirmation for
  unassigned operations and the one undo step come from that call.
- **Why:** one code path for the GUI and MCP. `finish` prepares the whole
  batch before it writes, so a refusal leaves the document and the history
  as they were.
- **Arguments:** `builtin` / `path` follow `load_machine`. `stock` is
  `{size, position?}` (the guide's block, with identity rotation, as the
  guide sets it). `origin` is `[x, y, z]`.
  `confirm_unassigned_operations` defaults to false, so an agent must
  confirm the change to unassigned operations in words, as the user does
  in the guide's Review step.
- **Live gate:** a call with `builtin` or `path` mounts a machine. It needs
  the `MachineEdit` approval in a live session, as `load_machine` does.
- **Dropped:** a separate `check_only` mode over `SetupGuideDraft::validate`.
  The issue does not ask for it, and a refused `finish` already checks
  without a change. The file `setup_tools.rs` was not extended: it is
  already over 400 lines.
- **Dropped:** a row in the `camcraft-mcp` skill. That is a process file.
  The generated `docs/agents/mcp-tools.md` and the site guide name the tool.
