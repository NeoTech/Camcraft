## #10281 - keep turning feed per revolution when spindle speed changes

**Decided.** Changing a turning operation's spindle speed through `EditOperationParams::with_spindle_rpm` or `EditOperationParams::with_params_patch` (thus also MCP `edit_operation` and scripts) scales the operation's per-revolution feeds so the feed per revolution stays the same, matching the operation page rule from #9627 (`spindle_row.rs`).

- Both `feed` and `plunge_feed` scale for every turning kind except `Threading`, where only `plunge_feed` scales because the cut runs at its `pitch` (lead).
- Clearing `spindle_rpm` back to `None` scales from the previous override back to the tool's speed for the setup material (`cutting_rows::rpm_in`), snapping within floating-point noise to six decimals so round-trips return to the original feed.
- If a lower speed makes a scaled feed too low to write in the program (`< 0.01 mm/min` or rounded error `> 0.5%`), the command is refused with the same message as the operation page and changes nothing.
- When `with_params_patch` sets `spindle_rpm` together with an explicit `feed` or `plunge_feed`, the explicitly named field is honored as given and only the unnamed per-revolution feed scales.
- When any feed changes, the cached toolpath `stamp` is dropped (`None`) so the operation reads Stale until regenerated, instead of silently posting the old mm/min moves under the new S word. Non-turning operations and no-op speed changes keep their stamp.
- `EditOperationParams::edit` and `EditOperationPage` do not auto-scale because the UI operation page already scales its draft feeds before applying, and `ApplyCuttingData` computes its target feeds explicitly for the suggested rpm.

**Why.** Leaving stored mm/min feeds unchanged when switching a G96 turning operation to G97 silently changes chip load (`feed / speed`); halving speed doubles feed per revolution. Scaling in the command keeps scripted and MCP edits safe and consistent with the operation page.

**Dropped.** Only adding a warning/note while still letting the chip load change silently.

**Cost to change later.** Self-contained in `camcraft_app::turn_feed::scale_for_speed`, called from `EditOperationParams::with_spindle_rpm` and `EditOperationParams::with_params_patch`.
