## #9902 - Face one-way passes, direction angle, and stepover overrun

**What was decided.**
- Added three opt-in `Face` pass parameters: `one_way: bool` (default `false`), `direction_angle: f64` (default `0.0`, finite degrees CCW from work `+X` in `[0.0, 360.0)`), and `stepover_overrun: f64` (default `0.0`, finite non-negative mm).
- Stored them on `OpParams::Face`'s `picks: FacePicks` value (alongside `path` and `equal_steps`, following the `#2832` `LadderPicks` pattern), while serializing them as flat top-level fields on `ParamsDto::Face` with `skip_serializing_if` at defaults and appending opt-in stamp bytes (`0xCA`, `0xCB`, `0xCC`) only when non-default.
- Refused `one_way && blend_turns` by name (both in `FaceParams::validate` and `OpParams::arc_turn_refusal`) and refused all three non-default options by name in the V2 Face planner (`face_v2::supported` and `v2::face::check`).
- Kept `direction_angle` rotation lattice-quantized on the output path via `face_turn.rs` in `camcraft-motion`, and delegated the app-level pass rotation through the existing `turn` path in `generate.rs` (overriding `band_turn` when `direction_angle != 0.0`).

**Why.**
- `FacePicks` avoids mechanical edits to ~330 existing `OpParams::Face` test literals and prevents merge conflicts with other branches that construct `OpParams::Face { ..., picks: Default::default() }`.
- Omitting default fields from `.camproj` JSON and stamp digests preserves byte-for-byte backward compatibility for existing projects and cached toolpaths.
- Refusing `one_way && blend_turns` avoids silently emitting sharp retracts when the user explicitly asked for row-end arc turns, and refusing non-default options in V2 Face preserves the Prime Directive until V2 supports them.

**What was considered and dropped.**
- Adding the three fields directly to `OpParams::Face`: touched ~350 files across `crates/app` and `crates/ui` and triggered almost the entire test suite in quick gate.
- Allowing `one_way` to silently ignore `blend_turns`: rejected as silent fallback.

**Cost to change later.**
- Low: `FacePicks` is internal to `OpParams::Face`; JSON/MCP keys, motion `FaceParams`, and UI rows are already flat and independent of the in-memory container. Adding V2 Face support later removes the three refusal arms in `face_v2.rs` and `v2/face.rs`.
