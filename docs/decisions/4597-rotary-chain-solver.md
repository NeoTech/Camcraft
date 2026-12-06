## #4597 - Rotary-chain solver for two-rotary 5-axis machines

**Decided:** one solver, `RotaryChain` in `camcraft-post`, for table/table, head/table and head/head machines. It is
built from the `.mch` rotary chain, solves the tool axis with one closed form (Paden-Kahan subproblem 2), proves the
interior of each move in closed form, and refuses by name each singular, out-of-travel or degenerate case. Every
angle that a post writes comes from it.

**Why:** a head rotary had no solver; three angle paths could disagree; the solver checked only the ends of a move;
two sign enums had opposite defaults.

**Dropped:** a solver for each layout or letter (more code paths, the same math); sampled checks of the interior of a
move (a sample count would decide safety); CAM-side acceleration scheduling (the controls plan it, see 3.11).

**Cost to change later:** the `.mch` fields of 3.1 and the `KinematicsError` variants of 3.7 become public data and
API. Adding a layout class is one row of 3.2.

## 1. What exists

- `crates/post/src/kinematics/` solves a table/table machine. Its names say A/C (`AcTrunnionConfig`, `types.rs:56`),
  but its math takes any two axis vectors and any spindle vector. `analytical_branches_validated` (`solve.rs:246`)
  gives two closed-form branches of the first angle, then the second angle from a projection. Branch choice
  (`solve.rs:112-216`) filters by rotary travel and takes the smallest weighted motion. At the pole, the second angle
  keeps its modal value (`solve.rs:273`).
- `crates/post/src/post/g93.rs` (`solve_g93_solved_moves`, :347) computes inverse-time feed. Its limits come from
  `AxisSpeedLimits.rotary_deg_per_min`.
- The `.mch` schema states a rotary chain as data (#1962): `parent`, `chain_order`, `turns_part`, `axis`, `pivot`,
  `offset`, `zero_offset`, `rollover`, `sign_convention` (each axis and machine level, `trunnion.rs:162`),
  `travel`, `nose_to_axis` (#804) and `controller.rtcp` (`trunnion.rs:149`).
- One pass calls `AcSolver` (#3590, e6c5beef1): `post/trunnion_ik.rs` posts a simultaneous section on a non-RTCP A/C
  table-table machine as pre-compensated `X Y Z A C`, with G93 feeds. It runs only when the machine states
  `controller.rtcp: false`, the section is simultaneous and the script declares `trunnionInverseKinematics = true`. No
  shipped script declares it yet. The same change gave `RotaryAxisConfig` a per-axis
  `sign: Option<RotarySignConvention>` (`None` uses the machine-level sign).
- Nothing calls the new chain solver of this decision.
  - The G43.4 posts write tool-relative letters from `crates/cl/src/cl/pose.rs:53`.
  - PR #4499 (qsmits, draft) adds a second, narrow joint-angle rule for an A-about-X with B-about-Y chain
    (`post/tilt_chain.rs`, `machine/tilt_chain.rs`).
  - `mach4.cps:169-243` has a third, JavaScript A/C solver for 3+2.
  - `machine::judge::pose_problems` (`judge.rs:85`) does no inverse kinematics.

## 2. What is missing

1. No solver for a head rotary (head/table, head/head).
2. Two sign enums with opposite defaults (`trunnion::RotarySignConvention::ToolRh`,
   `kinematics::types::RotarySignConvention::TableRightHand`). Nothing says what an unstated sign means.
3. No proof for the interior of a move: travel and the pole are checked only at the poses.
4. Three angle paths (this solver, #4499, `mach4.cps`) can disagree.
5. Only the A/C pass of #3590 uses solved machine coordinates, for one layout and for scripts that opt in. No check,
   simulation or other layout uses them (#3591, #1969, #4500).

## 3. Decision

### 3.1 The machine is data: `RotaryChain`

`RotaryChain` is built from the `.mch` parts. It holds exactly two rotaries in chain order from the machine frame,
plus the head data:

| Field | From `.mch` | Rule |
|---|---|---|
| letter (A, B or C) | part name | any letter; no code path depends on it |
| side: table or head | `turns_part` | stated, never guessed (#804) |
| unit axis at home | `axis` | refused if absent |
| pivot at home, machine frame | `pivot`, else parent pivot + `offset` | if both are stated and disagree by more than 1e-6 mm, refused |
| zero offset | `zero_offset` | 0 if absent |
| sign | per-axis `sign_convention`, else machine-level | if both are absent, refused by name |
| travel, rollover | `travel`, `rollover` | travel absent = refused for a tilt axis; a C may state continuous |
| rotary rate ceiling | `controller.synced_configuration.parts.<L>.max_normal_speed` (deg/min) | the one field for 3.6, 3.10 and G93 |
| spindle axis at home `s` | head part `spindle_axis`, else +Z | new optional field |
| gauge point | head pivot to spindle nose: `nose_to_axis` or new `gauge_point` | refused for a head layout if absent |

- **Sign enum:** the two enums merge into one, `RotarySignConvention { ToolRh, TableRh }`, owned by
  `machine/trunnion.rs`. The solver reads it for each axis.
- **Part frame:** the part frame equals the table frame at home, shifted by `wcs_offset`. A WCS rotation is out of
  scope; a setup that states one is refused by name.
- **Tool length:** an input for each move (from the tool), not a chain field.
- **Shape refusals:** each degenerate chain is its own named refusal at build time:
  - fewer or more than two rotaries;
  - axis ∥ axis;
  - spindle ∥ the head axis that carries the spindle directly (the inner head, or the only head of head/table): that
    rotary only spins the tool. A spindle ∥ the OUTER head axis at home is the normal pole of a C/A head, not a
    degenerate chain;
  - table axis ∥ head axis (head/table);
  - zero or non-finite vectors (NaN included).
- `AcTrunnionConfig` stays as a constructor of a table/table `RotaryChain`. Its tests keep their results.

### 3.2 Orientation: one closed form

Each rotation is written with its home axis, as a product of exponentials (Murray, Li and Sastry 1994, ch. 3). Let
`u` be the unit tool axis in the part frame and `s` the spindle axis at home:

| Class | Equation | Subproblem-2 form `exp(ω1 θ1) exp(ω2 θ2) p = q` |
|---|---|---|
| table/table (T1 outer, T2 inner) | `T1(θ1) T2(θ2) u = s` | ω1 = T1, ω2 = T2, p = u, q = s |
| head/head (H1 outer, H2 inner) | `u = H1(θ1) H2(θ2) s` | ω1 = H1, ω2 = H2, p = s, q = u |
| head/table (T table, H head) | `T(θ1) u = H(θ2) s` | `H(-θ2) T(θ1) u = s`: ω1 = H with -θ2, ω2 = T, p = u, q = s |

The subproblem has zero, one or two solutions in closed form. `orient.rs` solves it once for all classes (a new,
general `subproblem2`; the old `analytical_branches_validated` stays for `AcSolver`). Each class sets ω1, ω2, p, q
and the signs, then calls the same math. My et al. (2023) select the
equations by the rotary labels and their order along the chain in the same way.

- **Angle sign:** the physical angle is `φ = sign · (command - zero_offset)`, where `sign = +1` for `TableRh` and
  `-1` for `ToolRh` (ISO 841 / RS-274: a positive rotary command turns the tool right-handed about the axis relative
  to the work, so a table turns the work the other way).
- No iteration, no sampling.

### 3.3 Position: linear once the angles are known

The angles fix the rotations. X/Y/Z follow from the product of exponentials with the pivots:

- Table side: `P_table = Tpivot-chain(θ) · (tip + wcs_offset)`. Each table rotation is about its pivot.
- Head side: the tool tip is `G + H-chain(θ) · (−L · s)` from the gauge point `G`, where `L` is the tool length; each
  head rotation is about its pivot.
- `X/Y/Z = P_table − (tool tip offset of the head chain) − work_datum`.

The test expressions are written out from these definitions in each test comment.

### 3.4 Branches, by joint-space continuity

- **A branch is a continuous joint curve.** Along a move, the joint angles `θ(φ)` are a continuous solution of 3.2
  for the arc parameter `φ`. The two labels `delta ± alpha` of the first angle meet where `alpha = 0` (the arc touches
  the pole). At such a touch, the continuation that keeps both angles continuous is the same branch. Example: on an
  orthogonal B/C table, a tool axis that sweeps through vertical continues with B through 0 and C held. That is one
  branch, not a branch change.
- **A branch change inside a cut section** (a jump in a joint angle that no continuous curve gives) is a refusal,
  `BranchChange { move, axis, from, to }`. It is allowed only at a `SafeRetract` boundary. The unwind at a retract
  turns the part near the tool. It is handed to the collision sweep (#1973) and is never assumed safe.
- **Filter:** a candidate must be inside rotary travel AND inside linear X/Y/Z travel after compensation. The
  solved X/Y/Z of 3.3 are exact, so this check is exact. #1969 keeps the speed ceilings.
- **Tie-break, in order:**
  1. a continuous continuation of the modal branch;
  2. the smallest weighted joint motion from the modal pose, with weights `weight_1`, `weight_2`;
  3. within 1e-9 of a tie: the outer sign of the setup's preferred branch, if stated, else of the modal pose;
  4. the smaller absolute first angle;
  5. the positive first angle.
- **Visible:** the first pose of a section and each re-pick at a `SafeRetract` boundary are written in a post
  comment (`(BRANCH B+ C0)`) and on the setup sheet. A per-setup preferred-branch option is a later stage: an undoable
  command with its MCP tool, and a test for each choice.

### 3.5 The interior of a move is proven, not sampled

Between two poses, the tool axis follows a great-circle arc `u(φ) = a cos φ + b sin φ` (orthonormal `a`, `b`;
`slerp_unit`).

- **First angle.** It is `delta + σ·alpha`, where `cos alpha = (k · u(φ) − c0) / r`. The value `k · u(φ)` is a
  sinusoid in `φ`, so its extremes are closed form. `acos` is monotone, so the range of the first angle on each branch
  follows. The first angle is tracked unwrapped along the arc: `delta` is constant, and `alpha` is in `[0, π]`. Thus
  no `±π` wrap can fall inside the move.
- **Second angle, orthogonal chains** (ω1 ⊥ ω2 and the spindle ⊥ ω1, which covers A/C, B/C, A/B and orthogonal
  head/head). The angle of the rotary that owns the pole (C on a B/C table) is the azimuth of `u` about the pole
  direction, measured in the plane normal to it, plus a constant that is fixed for each branch. Example, B/C table:
  `C(θ2) u = B(−θ1) s`, and `B(−θ1) s` stays in the plane normal to B, so its azimuth about C is 0° or 180°. Proof of
  monotonicity: project the great circle onto the plane normal to the pole. The projection is an ellipse centred on the origin. If the arc does
  not pass through the pole, the ellipse does not pass through the origin. The azimuth of a point that moves along an
  ellipse around its centre is strictly monotone. So the second angle is monotone on the arc, and its range is given
  by its end values. An arc that does pass through the pole is the case of 3.4. Test: an interior-travel case on the
  second angle (a range of 20°, an arc whose ends are inside it).
- **Second angle, non-orthogonal chains** (nutating heads or tables). The monotone proof does not hold. Until the
  critical points of `dθ2/dφ` are solved in closed form (a trigonometric polynomial in `φ`), such a chain is accepted
  only if its second axis is continuous (no travel limit). Otherwise it is refused: `ChainShape: interior travel of
  axis C is not proven for a non-orthogonal chain`. Test: the nutating case with a limited second axis is refused.
- **Pole clearance.** Each class has a pole: a direction, fixed in the frame of the arc, where one rotary stops
  changing the tool axis. That is the inner table axis (table/table), the table axis (head/table) or the outer head
  axis (head/head). The smallest angle `ρ` from the arc to the pole is closed form (point to great-circle arc).
- The chord subdivision in `path.rs` stays for the tip deviation. It makes no decision.

### 3.6 Singularities: refusals with a reason

- **Through the pole** (`ρ ≤ pole tolerance`): the continuous branch of 3.4 holds the second angle and turns the first
  through zero. The tool axis error is at most `ρ`. The pole tolerance is the operation's angular tolerance, and the
  post writes the pass in a comment.
- **Near the pole** (`pole tolerance < ρ < pole cone`): each branch needs the second axis to turn by about `σ / sin ρ`.
  The exact value comes from the closed-form angles at the arc ends and at the point nearest the pole. If the turn,
  at the G93 time of the block, needs more than the rotary rate ceiling (3.1), or is more than 180°, the move is
  refused: `PoleRate { move, axis, clearance_deg, turn_deg, needs_deg_min, allows_deg_min }`, with the hint
  "tilt the tool axis away from the pole or split the pass".
- **Never:** a silent flip of the first angle, or a silent 180° turn of the second.
- **Later, opt-in:** the patch around a singular point of Grandguillaume et al. (2016). It is a separate issue.

### 3.7 Errors

These are new `KinematicsError` variants:

- `ChainShape`
- `Degenerate`
- `SignUnstated`
- `BranchChange`
- `InteriorTravel { move, axis, needs, min, max }`
- `PoleRate`
- `LinearTravel { move, axis, needs, min, max }`

Each is returned as `Result`, with no `unwrap`, `expect` or `panic!`. A hostile-input test feeds NaN, zero and
parallel axes through the `.mch` reader.

### 3.8 Output modes: one solver for all angle output

`OutputMode` is read from `controller.rtcp` and a new optional `controller.rtcp_form`:

| Mode | Controller | CAM writes |
|---|---|---|
| `Joint` (`rtcp: false`) | moves its joints only | compensated X/Y/Z, joint angles, G93 F; G49 on head chains (3.9) |
| `RtcpAngles` (`rtcp: true`, default form) | does the tip | part-frame tip X/Y/Z, joint angles of the machine's own chain, the dialect's RTCP words, G94 tip F |
| `RtcpVector` (`rtcp_form: "vector"`) | does the tip and picks the angles | tip X/Y/Z and I/J/K; refused unless the `.mch` states the control's branch rule (`rtcp_branch: "positive-first"` or similar), because the control, not CAM, then picks the branch |

- Each angle in each mode comes from `RotaryChain`.
- The post scripts read `SolvedMove` through one interface:
  - letters and their values;
  - the branch id;
  - the pole flag;
  - the G93 time;
  - a comment.
- **#4499 and `tilt_chain`:** PR #4499 is another author's open draft. This work does not change it. When #4499 merges,
  a follow-up issue (stacked on it, with its author's agreement) makes `joint_angles` and `chainAngles` call
  `RotaryChain`. Until then, the `RtcpAngles` route of this work serves only chains that #4499 does not cover. It
  refuses by name where the two would overlap.
- **`mach4.cps`:** stage 3 removes its JavaScript solver. The script then reads the interface above.

### 3.9 Tool length on head chains

- **Joint mode, head chain:** the solver applies the full tool length along the rotated spindle (3.3). The post
  writes `G49` (no controller length offset), because `G43` adds the length along a fixed Z only. A dialect that
  cannot cancel the length offset is refused by name.
- **Joint mode, table/table:** the spindle does not tilt, so `G43 H` stays.
- **RTCP modes:** the control applies the length (`G43.4 H` or the dialect's equal word).
- Tests: head/table and head/head positions at two tool lengths, with hand values.

### 3.10 Small machines: limits are refusals

The gate (#1969) judges the solved machine moves:

- **Linear travel after compensation, including the pivot swing:** this is in the branch filter (3.4). When no branch
  fits, the move is refused with `LinearTravel`. On a desktop machine, a pivot swing is large compared with the work
  area, so this refusal comes first.
- **Rotary travel:** in the branch filter and in 3.5.
- **Rotary rate, joint mode:** the G93 time of each block is `max(tip length / F, max_i |Δθ_i| / rate_i)`. A move with
  zero tip length gets the rotary bound alone. The post never asks for more than the ceiling; it slows the
  block. A rapid that the ceiling cannot meet is refused.
- **Rotary rate, RTCP modes:** the control limits its own rates. The gate writes a named note where the programmed tip
  feed needs more than a rotary ceiling. It is a note, not a refusal, because the control slows down.
- **Arcs:** G2/G3 inside a 5-axis section are linearised to tolerance first.
- **Unstated values:** an unstated rate or travel is named in the gate report. It is never treated as unlimited.

### 3.11 Feed scheduling from axis limits: decision

- **In scope:** the velocity bound of each block (3.10). It is exact and cheap. It is needed on a light machine,
  because a stepper control that is asked for more than its rate can lose position with no alarm.
- **Out of scope for now:** acceleration and jerk scheduling (Beudaert et al. 2012). The target controls plan
  acceleration themselves, with look-ahead from the block times. CAM cannot see their planner, so a CAM-side
  acceleration schedule would be a guess. Reopen this if a target control has no rotary look-ahead, or if a test cut
  stalls at corners.

### 3.12 Desktop 5-axis machines

Small 5-axis mills come with both routes. A control with tool-tip control uses `RtcpAngles`; a control without it uses
`Joint` with G93 (the post does the kinematics). Each layout is one of the three classes of 3.2, so no machine needs
its own code. A machine file for a vendor's machine goes into the repository only with numbers that the vendor
publishes or permits.

### 3.13 Layering and files

- Everything stays in `camcraft-post`. No new crate dependency. `app` gets no kinematics code. `machine::check_ops`
  (#1969) and the post pass (#3590) call through the existing re-exports.
- New files (400-line law):
  - `chain.rs`: `RotaryChain` and the shape refusals;
  - `orient.rs`: subproblem 2 for each class;
  - `position.rs`: the forward chain and the X/Y/Z;
  - `chain_solve.rs`: the pose branch filter and the tie-break;
  - `segment.rs`: one move: continuity, 3.5 and 3.6.
- Each file has a provenance line that names its sources.


### 3.14 As built (stages 1 and 2 on this branch)

- `ChainSpec` is a Rust value. The `.mch` mapping (the head fields of 3.1 and the merge of the two sign enums) is stage
  1b, a separate PR, because it changes the schema and every user of the old enum.
- `ChainSolver::solve_pose` gives one pose: the branch filter with rotary and linear travel, and the tie-break of 3.4.
- `ChainSolver::solve_move` and `check_move` give one move on the continuous joint curve, with the closed-form proof of
  3.5 and 3.6. `MoveLimits` states the pole tolerance, the pole cone and the rotary rate ceilings.
- One more refusal than 3.7 lists: `SegmentShape`, for a move whose tool axis turns by 180 degrees (the great-circle
  arc is not unique), that passes the anti-pole of the turn axis, or whose start pose does not give its start axis.
- A move switches branch through the pole only when the nearest point to the pole is strictly inside the arc. A
  move that starts or ends beside the pole stays on its branch, and its turn there is always judged for rate.
- Not proven inside a move: the linear X/Y/Z travel while a table turns. The chord subdivision of `path.rs` and the
  gate of #1969 judge it on the solved sub-moves. The ends of each move are in the branch filter.
- A spindle parallel to the OUTER head axis at home is legal (the pole of a C/A head). The degenerate case is a
  spindle parallel to the head axis that carries it directly.
- Non-orthogonal chains: a later stage can lift the refusal of 3.5 with the closed form for non-orthogonal rotary axes
  of Sørby (2007), "Inverse kinematics of five-axis machines near singular configurations", Int. J. Machine Tools and
  Manufacture 47, 299-306, doi:10.1016/j.ijmachtools.2006.03.011.

## 4. Tests (in `crates/post/tests/script_rotary/`)

- Expected values come from expressions derived from 3.2 and 3.3, written in the test comment, or from a public
  controller manual. No expected value comes from the solver under test.
- The tests land in the same PR as the code, so no red test lands without the known-fail marker.

1. The existing `ac_trunnion_ik.rs` tests pass unchanged through `RotaryChain`.
2. **Hand values, both branches, for each class.**
   - Orthogonal B/C table: `u = (i, j, k)`, `B = ±acos(k)`, `C` from `atan2(j, i)` with the stated sign. Cases: the
     pole, `(1, 0, 0)`, `(0, 1, 0)`, two oblique axes.
   - A/B table.
   - Head/head B on A.
   - Head/table B head with C table.
   - A 45° nutating table.
3. **Mixed signs:** B `tool_rh`, C `table_rh`, with hand values. An unstated sign is refused.
4. **Positions:**
   - an A/C table with an offset C centre, at three poses;
   - head/table and head/head at two tool lengths;
   - an inch `.mch`.
5. **Continuity:**
   - an arc through the pole passes (B through 0, C held);
   - an arc near the pole that needs a fast C turn is refused with `PoleRate`;
   - a jump of branch inside a cut is refused with `BranchChange`;
   - a rollover C that crosses 360°, and its unwind at a retract.
6. **Interior:**
   - the first angle out of travel only in the middle of a move;
   - the second angle out of travel in the middle (orthogonal);
   - the nutating chain with a limited second axis is refused.
7. **Linear travel in the branch filter:** one branch is out of Y travel and the other fits. The fitting branch is
   taken. If both are out, `LinearTravel`.
8. **Tie-break:** each rule of 3.4, one test each.
9. **Shape refusals:** each item of 3.1, one test each, and a hostile `.mch` (NaN, zero vector).
10. **Property test (labelled as a self-check, not an oracle):** `forward(inverse(p)) = p` within 1e-9 on a fixed grid
    for each class and branch.

## 5. Stages (one topic for each PR)

1. `RotaryChain` from an explicit Rust spec, orientation, position, the pose branch filter and tie-break (3.1-3.4
   for one pose, 3.7, 3.9), with tests 1-4 and 7-10. No change to posted output.
1b. The `.mch` mapping: the head fields of 3.1 (`spindle_axis`, gauge point) in the schema, and the merge of the two
   sign enums. The merge also covers the per-axis `RotaryAxisConfig.sign` of #3590, so each axis keeps one sign
   source. This is a separate PR because it changes the schema and every user of the old enum.
2. Interior proof, continuity along a move and `BranchChange`, singularities (3.4 along a move, 3.5, 3.6), with tests 5-6.
3. The post pass for `Joint` mode with G93: move the A/C pass of #3590 (`post/trunnion_ik.rs`) onto `RotaryChain`, so
   it serves every class, with its opt-in and refusals kept; then the `SolvedMove` script interface, then `mach4.cps` with its
   JavaScript solver removed (#3591).
4. The gate on the solved coordinates (#1969), with 3.10.
5. `RtcpAngles` for chains that #4499 does not cover, then the follow-up onto #4499 after it merges.
6. The per-setup preferred branch (a command and MCP tool).
7. Sample `.mch` files (part of #1970). Desktop machine files go upstream only with the vendor's permission.

## 6. Out of scope

- Changes to PR #4499 (another author's work).
- Simulation playback (#2592, #4500).
- Collision sweeps (#1973); the retract unwind is handed to it.
- Tool-axis smoothing (Beudaert et al. 2011).
- Acceleration scheduling (3.11).
- A WCS rotation on the table.

## 7. Checks

| Check | Where |
|---|---|
| AGENTS.md and layering | 3.13, 3.7 |
| Exact, not sampled, decisions | 3.2, 3.4, 3.5 |
| Singularities and each rotary limit are named refusals, never a silent flip | 3.4, 3.5, 3.6, 3.7 |
| Test values from closed form or public manuals | 4 |

## 8. Sources

- Murray, R. M., Li, Z., Sastry, S. S. (1994): *A Mathematical Introduction to Robotic Manipulation*, CRC Press,
  ch. 3 (product of exponentials; Paden-Kahan subproblems). The forward chain and every test expression derive from
  it.
- ISO 841 / RS-274 (ISO 6983-1): axis letters and the rotary sign.
- My, C. A. et al. (2023): a postprocessor framework for all 5-axis configurations (library item 5ax-037).
- Inverse kinematics for a spindle-tilting machine, configuration X'OYZBA (library item 5ax-035).
- Grandguillaume, L. et al. (2016): patching around a singular point (5ax-033). Background for 3.6.
- Lavernhe, S. et al.: kinematic prediction for inverse-time feed (5ax-047). Background for the G93 time.
- Beudaert, X. et al. (2012): feed interpolation from axis jerk (5ax-039). Reason for the decision in 3.11.
