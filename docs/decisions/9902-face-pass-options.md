## #9902 - Face one-way passes, direction angle, and stepover overrun

**What was decided.**
- Added three opt-in `Face` pass parameters: `one_way: bool` (default `false`), `direction_angle: f64` (default `0.0`, finite degrees CCW from work `+X` in `[0.0, 360.0)`), and `stepover_overrun: f64` (default `0.0`, finite non-negative mm).
- Stored them on `OpParams::Face`'s `picks: FacePicks` value (alongside `path` and `equal_steps`, following the `#2832` `LadderPicks` pattern), serialized them as flat top-level fields on `ParamsDto::Face` with `skip_serializing_if` at defaults, appended opt-in stamp bytes (`0xCA`, `0xCB`, `0xCC`) only when non-default (`mill2d::write_face_picks`), added conditional project version step `FACE_PASS_OPTIONS_PROJECT_VERSION = 117` (`face_pass_options_version.rs`, leaving 115–116 free for open PRs `#9508`/`#7357`), and stepped the cut-recipe library version to `4` (`FACE_PASS_OPTIONS_VERSION` in `cut_recipe.rs`) whenever any of the three options is non-default so older builds refuse project files and recipes instead of silently dropping them.
- In `one_way` mode under M3 (CW spindle), every row runs in the same direction with uncut material on the **right** for `climb: true` and on the **left** for `climb: false` (`(up, first_forward) = (!climb, true)` with no pick, so passes cut along `+direction_angle` and step `-Y` for climb / `+Y` for conventional). Multi-row (`rows > 1`) start or exit picks whose corner sense disagrees with `climb` in `one_way` mode are refused by name; 1-row faces accept any corner since there is no stepover between rows.
- Extended `face_entry::air_lead_for` for `one_way` (`all_rows: true`) to compute the stock-clearing run-on across all solid-plunging rows and check forbidden zones along every row start that receives the lead, not just the first plunge.
- On stock-source Face ops (`SrcRef::Stock`) with `stepover_overrun > 0`, widened `verify_region` across the stepover axis by `stepover_overrun` (in the rotated `laid` frame, turned back by `-turn`) so `Mode::Boundary`'s edge-crossing check does not false-positive when `stepover_overrun >= tool_radius`, while real part, neighbor, fixture, and exclude checks remain unchanged.
- Refused `one_way && blend_turns` by name, refused non-zero `direction_angle` when an open boundary chain already sets the pass orientation, and refused all three non-default options by name in the V2 Face planner (`face_v2::supported` and `v2::face::check`).

**Why.**
- `FacePicks` avoids mechanical edits to ~330 existing `OpParams::Face` test literals and prevents merge conflicts on `main`.
- Conditional project version step v117 and cut-recipe library version 4 protect older builds from silently posting a default Face toolpath when opening a file or recipe saved with any `#9902` option, while keeping legacy/default files at v88 and default recipes at v1.
- Using `up = !climb, first_forward = true` ensures climb cuts truly keep uncut stock on the right of travel (and cuts run in the `+direction_angle` direction), while refusing mismatched multi-row corner picks and non-zero `direction_angle` with an open boundary prevents silent overrides.
- Checking `blocked` along every one-way row start closes the non-centre-cutting air-lead bypass through exclude boundaries on later rows.

**What was considered and dropped.**
- Adding the three fields directly to `OpParams::Face`: touched ~350 files across `crates/app` and `crates/ui`.
- Stepping `+Y` with `+X` cuts for `climb: true`: leaves uncut material on the left (conventional milling under M3).
- Letting non-zero `direction_angle` silently replace an open boundary chain's orientation: created a discontinuity at `0°` vs `0.001°` and hid the override.

**Cost to change later.**
- Low: `FacePicks` is internal to `OpParams::Face`, and conditional version v117 / cut-recipe v4 follow the standard version chains. Adding V2 Face support later removes the three refusal arms in `face_v2.rs` and `v2/face.rs`.
