## #3573 - Reamer and counterbore tool kinds

**What was decided**

1. `ToolKind` gets `Reamer` and `Counterbore`. The file words are `"reamer"`
   and `"counterbore"` in the project file, the `.camtools` library, the
   catalog asset and the MCP tool definition.
2. The two kinds add no field to `Tool`. They read fields that exist:
   - Reamer: `tip_angle` is the included angle of the lead chamfer (90 is a
     45 degree lead). `tip_diameter` is the front diameter where the chamfer
     starts. The lead length follows from the two. Both 0 is a square front.
   - Counterbore: `tip_diameter` is the pilot diameter (0 is no pilot).
     `width` is the pilot length.
   - Lengths are from the tool tip, as on each other kind. The tip of a
     piloted counterbore is the end of its pilot, so `flute_len` includes
     the pilot.
3. The rules and the outline are in one new module,
   `camcraft_tools::hole_kinds`. `Tool::profile` draws the lead chamfer and
   the pilot. `Tool::why_not_sane` names the first broken rule.
4. The hole cycles (`HOLE_CYCLES`) accept the two kinds. On `Auto`:
   - a reamer runs the reaming cycle (`CycleKind::Ream`, G85: feed in, feed
     out). The existing ream door refuses a reamer that is wider than the
     hole, and a stepped hole;
   - a counterbore runs one plunge (`CycleKind::Drill`) with the operation's
     dwell (G82 when the dwell is over 0). It never pecks.
5. A counterbore that is wider than the hole, or a stepped hole, needs a
   stated depth (`bottom_z`). Without it the cycle refuses by name. With no
   stated depth it would follow the narrow hole to its floor.
6. A hole cycle refuses a piloted counterbore by name
   (`hole_kinds::cycle_refusal`). The NC program simulation refuses it too.
   The follow-up is #4990.
7. A `.camtools` library that holds one of the two kinds says version 9
   (`HOLE_KINDS_VERSION`). A library without one keeps its older number.
   The project file gets no version step: the kind word is additive.
8. The catalog gets `RM-0600` (6 mm reamer, 45 degree lead from 5 mm, HSS,
   6 flutes, not centre-cutting) and `CB-1100` (11 mm counterbore, no pilot,
   HSS, 3 flutes). The speeds and feeds are our own numbers for aluminum:
   about one third of the speed of the 6 mm drill for the reamer.
9. The tool library window gets one new category under "Hole making":
   "Reamers, counterbores". The tool editor gets four rows: "Lead angle
   (deg)", "Front diameter", "Pilot diameter", "Pilot length".
10. The NC and document stock simulations refuse a reamer with a lead
    chamfer by name. Their playback paths refuse it too. A reamer with a
    square front remains supported.

**Why**

- No new field: each `Tool { .. }` literal in the tests and each DTO would
  change for two numbers. The code base already reads `tip_angle` and
  `width` by kind (drill point, thread V, blade width). `tip_diameter` is
  the same quantity on a flat-tip chamfer mill: the diameter of the front
  face of a cone.
- The simulation and the gouge check read one cylinder of the cutting
  diameter from the tool tip (the same as a tap and a boring bar).
  - For a reamer with a square front the cylinder is the exact tool.
    A lead chamfer needs a front radius and an offset above the tip. The
    available simulation shapes do not carry these values, so they refuse
    this shape.
  - For a counterbore without a pilot the cylinder is the exact tool.
  - For a piloted counterbore the cylinder is wrong: it cuts the pilot
    length too deep at the full diameter. A wrong simulation is worse than
    a refusal, so the cycle refuses the tool until #4990.
- The library version step: the issue asks for it. An older reader then
  refuses the file by its version, with the usual message.
- The project file has no step because an older build refuses the unknown
  kind word by name. This is the precedent of the form mill (#3369).

**Considered and dropped**

- A flat cylinder for a chamfered reamer. Dropped: it removes the chamfer
  ring that the real tool leaves and understates the remaining stock.
  Full outline support is deferred beyond this review fix.
- New fields `lead_len`, `pilot_d`, `pilot_len` on `Tool`. Dropped: see
  "Why". The cost to change later is one field move in `hole_kinds`, the
  DTOs and a file version step.
- z = 0 at the cutting face of a piloted counterbore, with the pilot below
  the tip. Dropped: no check would see the pilot. A pilot that hits solid
  material would pass silently.
- A stepped simulation atom in this PR. Dropped: it changes the stock
  simulation, the gouge check and the reach check. It is its own issue
  (#4990, `effort:high`).
- A required dwell for a counterbore. Dropped: the dwell is the user's
  parameter. The cycle records the dwell that the operation states.
- A depth correction on a reamer for its lead chamfer on a through hole.
  Dropped: the break-through parameter of the operation does this, and the
  reaming cycle adds no point length today (#2441).
- Reamer and counterbore types in the machine tool tables (Hurco `.TCM`,
  PathPilot `.csv`). Dropped: the exports refuse the two kinds by name
  through their existing catch-all, and the imports do not make them.

**Cost to change later**

- The file words `"reamer"` and `"counterbore"`, the meaning of
  `tip_angle`, `tip_diameter` and `width` on the two kinds, and library
  version 9 are a file contract after the cut.
- The stamp codes 24 and 25 (`stamp_tool.rs`) and the UI kind numbers 24
  and 25 (`state.rs`) are append-only.
