## #4878 - CAMCRAFT_PLANNER names operation kinds

**Decided.** `CAMCRAFT_PLANNER` is a comma list of operation kind names
(`pocket,offset`). `PlannerSelection` in
`crates/app/src/operation/planner_switch.rs` parses it. The generate
dispatch asks `planner_engine_for(kind)`: the kernel when the kind is named,
else the old planner. The rules:

1. A name that is not known gives one warning in the log, and the old
   planner runs for it. The known names of the same value still count.
2. A kind that is not named runs on the old planner. This replaces the
   #4055 rule that refused each unmoved phase-1 kind under `new`.
3. A named kind that the kernel does not plan (not in `KERNEL_KINDS`) is
   refused by name at generate. This now applies to kinds outside phase 1
   too (for example `drill`): before, `check_engine(Drill, New)` passed and
   the old planner ran in silence.
4. Not set, empty or `old` names no kind: the default output does not
   change.

A name matches the kind's type name (`Offset2D`, `Pocket3D`), its panel
label (`2D Pocket`, `V-Carve`) or a short name (`offset`, `adaptive`,
`chamfer`). Case, spaces, `_` and `-` do not count, so the project file keys
(`offset2_d`, `trochoidal_slot`) match too. Type names are matched before
labels, so that a label cannot hide a type name.

`new` and `kernel` stay as names: they select the kinds in `KERNEL_KINDS`
(today the 2D Pocket). The existing messages that say `CAMCRAFT_PLANNER=new`
stay true.

**Read when.** One time per process, at the first generation (`OnceLock`,
as #4407 kept it). Tests never set the variable: they parse a selection and
pass the engine (`run_job_on`, `generate_on`, `GenerateOperation::new_on`
keep their `PlannerEngine` argument).

**Later: a project or MCP setting.** A project setting can hold a
`PlannerSelection` and pass `selection.engine_for(kind)` where `Staged::finish`
and `run_job` now call `planner_engine_for`. No user command is added here,
so no `MCP:` follow-up is filed.

**Dropped.**
- `new` as "every phase-1 kind, refuse the unmoved ones": rule 2 forbids it.
- `new` as an unknown name with a warning: it breaks the documented value
  and the text of the kernel's own refusals.
- A refusal at startup for a named kind that the kernel cannot plan: the
  issue asks for a refusal by name at generate, and a refusal at startup
  stops all kinds.
- `planner_engine()` (one engine for the process): removed. Its two callers
  use `planner_engine_for(kind)`.

**Cost to change.** Small: one module and two call sites.
