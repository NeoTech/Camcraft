## #4583 - Plasma path rules, THC lock spans and action points

**What was decided.**

- The rule set lives in `motion::sheet::rules` (shared by the 2D sheet
  kinds). This PR wires it into the plasma profile only. Laser and
  waterjet keep their paths unchanged (#5052).
- Four rules: corner, small-hole THC lock, cut end and lead-in. Each
  rule has a feed factor in (0, 1] and an optional THC lock. A manual
  action point is an XY point, a length, a feed factor, a THC lock and
  an optional signal name. The point projects to the nearest lit move of
  any contour, within 1.5 kerf widths (the start/exit pick reach). A
  point farther away is refused by name.
- Corners are read on the part contour (the nominal ring), not on the
  kerf path. The outer kerf offset rounds a convex corner, so the path
  itself shows no sharp turn there. Each corner projects to the ride of
  the cut (between the lead-in and the lead-out). A corner at the seam is
  met one lap before or after as well.
- Each piece takes the slowest factor of the intervals that hold over
  it. Factors do not multiply. With no rule, the small-hole feed is the
  same number as before (`f * small`).
- The cut-end rule covers the last `distance` mm of the contour and the
  lead-out, so the THC stays locked to the torch off.
- The pieces are split at interval ends: a line at its fraction, an arc
  at its fraction of the sweep about the same centre. A boundary closer
  than 1 um to a piece end does not split it.
- The CL plasma record gets signal spans (`THC OFF` / `THC ON` and
  `SIGNAL ON` / `SIGNAL OFF <NAME>`), in the `.cl` dump, the `.cnc`
  stream and the project cache. A span lies inside one torch span.
- The post engine refuses a signal record by name when the script has no
  `onThcOff` / `onThcOn` (or `onSignalOn` / `onSignalOff`) hook. A THC
  lock is a safety signal and is never dropped in silence.
- The Tormach PathPilot plasma post gets two string options,
  `thcOffCode` and `thcOnCode`. UM10720 names no THC lock code that a
  program writes, so the post invents none. The user states the blocks
  of the control. An empty block, or one with a comment, a `;` or a `%`,
  is refused by name. The post defines no named-signal hooks, so a named
  signal is refused by the engine.
- Refused by name at generation:
  - any rule under control compensation (G41/G42). The post writes the
    programmed part contour there, so the slowed and locked stretches
    would not reach the program;
  - a rule that slows the feed while the feed is the controller's
    (AutoFS). A THC lock alone is permitted with AutoFS.
- The rules are in the op params, the project file (absent when off),
  the MCP params patch (the same keys) and the op stamp. The stamp
  writes rule bytes only when a rule is set, so each existing cached
  path keeps its stamp.

**Why.** The issue asks for slowdown and THC lock at corners, small
holes, lead-ins and cut ends, manual action points, and a named refusal
when a post cannot voice a signal. The LinuxCNC Plasma Primer names the
places where the THC must be locked. SheetCam's public manual names the
rule set (behaviour only).

**Dropped (follow-up issues).**

- The corner dwell (#5053). The CL has no dwell move inside a cut, and a dwell
  needs its own record and post hook.
- Laser and waterjet rules (feed factor; no THC) (#5052).
- An action point given as a distance along a contour. A contour id is
  its cut-order position, which changes when the geometry changes. An XY
  point is stable.
- The rules under control compensation (the programmed path would need
  the same split) (#5054).
- The plasma property page in the UI (#5055). MCP and the project file carry the
  rules now. The UI shows nothing new and changes nothing.

**Cost to change later.** The record words and the DTO keys are new and
additive. A change of their names is a project-file and stream change.
