## #3325 - Engrave start and exit points (the Engrave slice of the 2D ring and chain kinds)

**What was decided.**

1. **One kind for this slice.** `Engrave` takes a start pick and an exit
   pick under `PickCapability::Chain`. `2D Chamfer`, `2D Pocket`, `2D Offset`
   and `Circular` keep `NotTaken(PICK_OWED)`.
2. **Reuse `machining2d::trace_picked`.** When no non-empty `"Do not touch"`
   keep-out is active and the source is not a sketch stroke, `Engrave`
   routes through `machining2d::trace_picked(&region, &trace, picks, d * 1.5)`,
   using the exact same loop reordering, foot seating, `1.5 x tool diameter`
   reach law, and empty-pick parity as `Trace`.
3. **Refuse `"Do not touch"` + picks by name.** `machining2d::trace_avoid`
   does not plan start/exit picks. Rather than silently ignoring a user's
   pick when a non-empty `AvoidSpec` is present, `generate.rs` refuses by
   name (`"Engrave: a start or exit point is not taken with 'Do not touch' yet - clear the point or the keep-out"`).
   An empty `AvoidSpec` falls through to `trace_picked`.
4. **Refuse sketch strokes and tilted (3+2) Engrave by name.**
   - `generate.rs` refuses non-empty picks on sketch strokes (`sketch_mark`)
     with `"Engrave: a start or exit point is not taken on a sketch pick yet..."`.
   - `pick_kinds.rs` refuses non-empty picks on `OpParams::Engrave { tilt: Some(_), .. }`
     with `"a <start|exit> point is not taken on a tilted (3+2) engrave yet - clear it or the tilt"`.
5. **UI and MCP.** `start_exit_rows::trace_groups` widens to match
   `OpParams::Engrave` on Geometry (`SEC_GEO`) with the same typed X/Y
   groups. `mcp::tools::s_edit_op` lists `Engrave` limits alongside `Trace`.

**Why.**

`Engrave` shares `TraceParams` and `trace_picked` with `Trace`, so reusing
the existing planner keeps the change bounded to `crates/app` and
`crates/ui` with zero new motion geometry code and preserves byte-identical
output when no pick is set. Refusing `"Do not touch"` + picks obeys the
Prime Directive instead of dropping the user's pick silently.

**Considered and dropped.**

- Extending `machining2d::trace_avoid` to accept `PathPicks` in this PR:
  dropped to keep the PR strictly bounded to one kind without adding new
  keep-out path-routing interactions; can be added later without breaking
  any stored field.
- Silently dropping `picks` when `avoid_spec` or `sketch_mark` is active:
  dropped under the Prime Directive (visible refusal by name).

**Cost to change later.**

Low. Adding pick support to `trace_avoid` later only replaces the refusal
arm in `crates/app/src/operation/generate.rs` with `trace_avoid_picked`.
