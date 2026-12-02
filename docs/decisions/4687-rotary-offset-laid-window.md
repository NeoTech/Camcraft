## #4687 - Rotary Offset window on a bar lying flat

**Decided.**
1. On a laid bar only a `Fixed` Top or Bottom height is an axial station, measured from the axis origin. A reference height (TopOf/BottomOf Model, Stock or Selection, or WorkOffset) leaves that side open. A new or existing op with default heights roughs the whole bar.
2. The window limits the tool EDGE. The tool centre may stand one tool radius past a station. Rotary Contour reads its stations as ball centres, so the two differ by the tool radius. The UI hint says so.
3. A window that clips the work adds a note. A window that covers no station refuses by name. A non-finite window refuses by name.
4. The laid test in `operation/rotary_window.rs` uses a private `LYING = 0.0175`, a copy of the motion constant `LEAN_MIN` (`rotary.rs:70`).

**Why.** A default op has TopOfModel and BottomOfModel heights. On a laid bar these resolve to the bar diameter, not to a length. Read as stations, they would rough only a short part of the bar and leave the rest uncut. Only a `Fixed` height is a deliberate station.

**Considered and dropped.**
- A project-file migration: the file holds no axis at load time, so it cannot tell a laid op.
- A refusal that waits for the user to confirm the window: it would break every laid-bar op, because the heights are required fields.

**Residual risk.** A saved op with `Fixed` world heights on a laid bar now clips to those stations. The note names the clip. There is no migration.

**Cost to change.** Small. The rule is one function. A shared `pub const` for the lean limit is a follow-up (a new `P7` issue is not filed here).
