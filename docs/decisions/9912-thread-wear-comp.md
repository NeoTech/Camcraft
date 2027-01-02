## #9912 - Opt-in wear cutter compensation (G41/G42) on helical milled threads

**What was decided:**

1. `ThreadPasses` gains an opt-in `wear: bool` field (default `false`), persisted in `ThreadPassesDto` as additive optional `wear_comp: bool` (`skip_serializing_if = "is_false"`), digested in the operation stamp with marker `0xEB` only when `true`, and restored as a known default field in `params_patch::fields` (#9151) so MCP/JSON patches can set and reset `"wear_comp"`.
2. When `wear` is `true`, each radial pass and axial level wraps its lead-in arc, helical orbit, and lead-out arc in a `CompSpan` with `wear: true`:
   - A straight linear engage block carrying `G41`/`G42` runs tangent into the lead-in arc at `q.lead_feed`.
   - The helical lead-in arc, orbit half-arcs, and lead-out arc stay identical to the uncompensated ride (preserving #9391 tooth-scaled feeds).
   - A straight linear cancel block carrying `G40` runs tangent out of the lead-out arc at `q.lead_feed`.
   - Side follows travel and feature side (`CompSide::Left` when counter-clockwise in a hole or clockwise around a boss; `CompSide::Right` otherwise), covering both thread hands, climb/conventional, and M3/M4.
3. Straight-block length and early refusal:
   - Internal hole: `0.6 * (hole_radius - tool_radius)`, keeping 40% radial clearance between the tooth crests and the drilled minor wall.
   - External boss: `tool_radius`, running outward into open air.
   - Minimum straight length: `WEAR_STRAIGHT_MIN = 0.1 mm` (~0.004 in). Both `thread_op::door` (command door) and `thread_mill` (generator) share `wear_room_refusal` and refuse shorter straights by name.
4. Scope is headless (motion, app, project DTO, stamp, and MCP params-patch); a GUI checkbox on the Thread property panel is deferred to a separate UI follow-up PR.

**Why:**

- Operators adjust thread pitch diameter at the CNC control with a small wear delta (a few hundredths of a millimetre) for tool deflection and insert wear without reposting.
- Keeping 40% radial clearance in an internal bore ensures the straight engage, straight cancel, inter-pass transfers, and exit retract never contact the minor wall.
- Using `q.lead_feed` on the straight engage and cancel matches the adjacent lead arc's feed (never exceeding the stated cutting-edge feed on either internal or external threads).
- Validating room in `thread_op::door` as well as `thread_mill` follows the Prime Directive ("Validate early").
- Keeping `wear` default `false` and skipping serialization/digest bytes when `false` preserves all existing thread toolpaths, digests, and `.camproj` files byte-for-byte.

**Considered and dropped:**

- Control-mode (full-radius) compensation on milled threads: dropped because internal bores often lack a full cutter radius of clearance for a startup ramp, whereas wear compensation fits inside normal tap-drill clearances.
- Adding the Thread property-panel checkbox in this PR: deferred to a small follow-up UI PR so this safety-floor motion/post/MCP change stays focused and needs no UI layout/screenshot changes.

**Cost to change later:**

- `WEAR_STRAIGHT_MIN` and `wear_straight_mm` are isolated in `thread_passes.rs`. Adding a UI checkbox later only binds `passes.wear` in `crates/ui/src/egui_app/thread_page.rs` and `op_page/table_kinds_features.rs` with zero motion or schema changes.
