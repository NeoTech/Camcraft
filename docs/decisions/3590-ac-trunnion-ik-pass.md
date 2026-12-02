## #3590 - Non-RTCP AC trunnion IK and G93 pass in post::engine

**What was decided.**

- `RotaryAxisConfig` gets `sign: Option<RotarySignConvention>`. `None`
  uses the machine-level `sign`. `ValidatedTrunnion` holds the resolved
  `sign_a` and `sign_c`. The forward and inverse math use the sign of each
  axis. A config without per-axis signs gives the same numbers as before.
- `post::trunnion_config::ac_trunnion(&Machine, &TrunnionOverrides)`
  builds `AcTrunnionConfig` and `AxisSpeedLimits`. `machine_of` reads a
  `Machine` from the raw `.mch` tree or from the engine mirror, because
  the app posts with the mirror.
- The builder refuses these by name: rotaries other than exactly A and C;
  a C that does not ride on A; a rotary that turns the head; a rotary
  without an axis vector; an A without a pivot (unless the setup states
  one); a C without an offset.
- Setup overrides are the stream parameters `TrunnionAPivot`,
  `TrunnionWcsOffset` and `TrunnionWorkDatum`. Each is three numbers in mm.
  A value that is not three finite numbers is refused by name.
- Default `wcs_offset` is zero. Default `work_datum` is the C centre at
  home (`a_pivot + c_offset`). Thus at `A = C = 0` the posted XYZ is the
  stream's tool tip, the same as a 3-axis program on that work offset.
- `post::trunnion_ik::apply` runs after `invert::apply`. It runs only when
  all of these are true:
  - the machine states `controller.rtcp: false`;
  - the section states `PARAM SectionMode "simultaneous 5-axis"`;
  - the script declares `trunnionInverseKinematics = true`.

  Each other stream comes back unchanged.
- The stream's A/B/C angles are read as the part-frame tool axis
  (`cl::angles_to_axis`), because that is what the stream carries. They are
  not machine angles.
- A zero-motion duplicate (same tip and axis as the move before) is
  dropped before the solve. A zero-motion segment that the G93 solver skips
  is dropped too. The one exception is the first block of a section, which
  positions the machine.
- The pass posts each solved segment as one move: machine `X Y Z`,
  `A`, `B = 0` and `C`. The script reads the inverse-time feed as
  `properties.InverseTimeFeed` (min^-1). It is `null` on a rapid and on the
  first positioning block. `FeedRate` keeps the programmed mm/min.
- The pass refuses these by name: an arc; a canned cycle; cutter
  compensation; a probing, threading, torch or jet record. The solver's own
  refusals (out of travel, a branch change in a cut, a subdivision limit)
  reach the user with the operation name.
- Each solved pose is checked against the stated linear travel of X, Y
  and Z (review of PR #4991). A linear `travel` is a stroke in program
  coordinates (`assets/machines/AGENTS.md`, #457), so the check reads the
  posted XYZ. A pose outside it is refused by name. The end points are
  sufficient: a straight machine move between two poses in the travel box
  stays in that box. An axis that states no travel is not checked.
  Dropped: a check of the source points only. A tilt about a far pivot
  moves the solved XYZ out of travel while each source point stays in it.
  Dropped (second review of PR #4991): the posted XYZ plus the work datum.
  That reads the travel as a machine-frame band, which the machine-file
  rule forbids. The shared test machine had the Z band `-250..0`; it now
  has the full stroke `-250..250`, as the rule states.
- Each rapid is chord-subdivided as a feed is (`subdivide_rapids`). A
  rapid that turns A or C in one block moves the tip off its stated line
  (1.69 mm in the review case).
- A section starts where the machine is (second review of PR #4991):
  - After a section that the pass solved, the solver starts from that
    last pose (`kinematics::solve_path_from`) and keeps its A and C
    winding. The pose is carried as machine XYZ with the work datum added,
    so a datum change between sections keeps the physical pose. The move
    into the section is subdivided from there.
  - After a pose with stated A, B and C all zero (or absent) of a
    section that the pass left alone, the move into the section is
    subdivided from that tip.
  - Each other unsolved pose is refused by name (B1, latest review of
    PR #4991). The script posts that pose, so the pass does not know the
    machine A and C there. A vertical tool axis does not establish C:
    an indexed A0 C90 pose must not start a solver at C0.
    Dropped: accept each vertical tool axis as a 3-axis pose. A full
    turn about A or B and each C rotation also leave that axis vertical.
    Dropped: seed C from the unsolved stream. Its posted XYZ is not
    established as the machine XYZ for that C.
  - The first move of a section is always posted, also when it repeats
    the carried pose. It positions the machine for the section.

  Dropped: a new solver for each section. It forgets the C winding (a
  360° table turn for the same pose) and posts the entry as one block.

**Why.** The issue asks for one shared Rust solver for `machine::check_ops`
and the posts. A manifest flag keeps every shipped post unchanged until a
post is verified on the pre-compensated stream, as `axisInversion` does.
The extra properties ride beside the records, so `MoveRec` and its many
constructors do not change.

**Dropped.**

- A new `MoveRec` field for the G93 value. It touches each constructor in
  several crates.
- `PARAM` records for each block's G93 value. `onParameter` would see them,
  and a stale value would stay in the parameter set.
- A `work_datum` of zero by default. Then a pose at `A = C = 0` would post
  at the pivot plus the offset, not at the tip.
- A refusal of B in the stream. The stream's B is part of the tool-axis
  encoding, not a machine B axis.

**Cost to change later.** The property name, the manifest flag and the three
parameter names are a contract with post scripts. A rename touches each
opting-in script. No shipped script opts in yet.
