## #8324 - Kernel vertical arc ramp entry (`EntryKind::ArcRamp`)

**Decided.** Added `EntryKind::ArcRamp` (`"arc ramp"`) to
`camcraft_pathkernel::entry` as a vertical circular ramp in the plane spanned
by the first cut's unit direction `u` and `+Z`, ending tangent to `+u` at
`ctx.start` with steepest slope at most `MaterialChoice::angle()`.

- Radius search starts at `ctx.stage.arc().radius().max(r_min)` and halves
  toward `r_min = h / (1 - cos(angle))` (up to 24 tries), picking the first
  radius whose segment `[start, s]` clears the legal tool-centre room and the
  cleared band.
- Uses `Proof::IntoMaterial` over `Region::sweep(&[vec![start, s]], ROOM_TOL)`.
- When `ArcRamp` is the asked kind and no radius fits, it refuses by name
  (`ARC_RAMP_NO_ROOM`) rather than substituting a straight ramp, helix or plunge.
- In `contour_v2_entry.rs`, `Entry3D::Arc` (both first entry and level
  transition) maps to `EntryKind::ArcRamp` with `ARC_MAX_ANGLE_DEG = 89.0`
  (matching v1's quarter-turn arc reach within ~1.02× the drop while staying
  strictly below `MaterialChoice`'s 90° bound). `DEBUGGING V2 PATHS` stays OFF
  by default and held at the post; no stamp bump is needed.

**Dropped.** Reusing `EntryKind::ArcLead` (an air entry with a flat XY arc
lead, not a vertical ramp into material) and capping `Entry3D::Arc` at
`DEFAULT_RAMP_ANGLE` (2°–3°, which would require ~190–286 mm of room for a
5 mm drop).

**Cost to change.** Small: `EntryKind::ArcRamp`, `material::arc_ramp`, and the
`contour_v2` / `contour_v2_entry` / `pen` wiring.
