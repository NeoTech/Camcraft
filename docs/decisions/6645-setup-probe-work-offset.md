## #6645 - Setup "Probe work offset" toggle (`SetSetupProbeWorkOffset`)

**What was decided.**

- Default probe operation parameters for `SetSetupProbeWorkOffset`: creates
  a `Probe` operation (`ProbeWCS<n>`, `order: Some(0)`, `SrcRef::Stock`)
  using the first `ToolKind::Probe` tool in the document library, with
  `ProbeMode::Face`, `ProbeDir::ZNeg`, `target` at the top center of the
  setup's stock bounding box (`model::anchor_point(&stock_box, [1, 1, 2])`),
  `clearance_z: Height::of(HeightReference::TopOfStock, 25.0)`,
  `size: [0.0, 0.0]`, `approach: 5.0`, `tolerance: 0.5`,
  `overtravel: default_overtravel(0.5)`, and `set_wcs` matching the setup's
  work offset (`0..=5`).
- Command-creation validation: `SetSetupProbeWorkOffset::new` refuses when
  no setup exists (`"no setup in document"`), when no probe tool is in the
  library, when the setup has no stock yet, or when the setup's work offset
  is above G59 (`slot > 5` -> `"the work offset to set must be one of
  G54..G59"`, matching `probe_op::probe_params`).
- Syncing with `SetSetupWorkOffset`, safety floor, and format compatibility (breaking):
  `OperationMeta` and `OperationDto` gain `setup_work_offset_probe: bool`
  (default `false`, omitted from JSON when `false`). Any project holding at
  least one operation with `setup_work_offset_probe: true` writes conditional
  project version `SETUP_PROBE_PROJECT_VERSION = 103` (`crates/app/src/project/setup_probe_wire.rs`),
  standing above `MANUAL_LOAD_PROJECT_VERSION = 102` (`#7127`). Older readers
  supporting up to v102 reject v103 with `ProjectError::UnsupportedVersion`
  instead of silently ignoring the unknown key, dropping the probe binding on
  resave, and posting mismatched `G10` writes without warnings. Legacy and
  user-created probe projects without `setup_work_offset_probe: true` keep
  their existing project version (`88`, or whichever other conditional step
  applies). `setup_probe_wire::check` also rejects corrupt files where
  `setup_work_offset_probe: true` sits on a non-`Probe` operation or lacks a
  `G54..G59` (`0..=5`) `set_wcs`. `SetSetupWorkOffset` updates that setup's
  probe op's `set_wcs` in the same undo step (dropping its stamp so an
  already-generated op reads `Stale` until regenerated) and refuses a pick
  above G59 while setup probing is enabled. `EditOperationParams` refuses
  editing `set_wcs` directly on a setup probe op, `SetOperationSetup` refuses
  moving it across setups, and `posting::gated_ops` refuses posting if a
  setup probe op's `set_wcs` ever disagrees with its setup's `wcs_slot`.
- Separating setup-managed vs. user-created probes: `find_setup_probe`
  matches only operations with `OperationMeta::setup_work_offset_probe ==
  true`. User-created `Probe { set_wcs: Some(_), .. }` operations (including
  catalog `probing/probe-face`) never trigger "already has a probe" and are
  never deleted when disabling the toggle.
- MCP module placement: `set_setup_probe_work_offset` lives in its own
  `crates/app/src/mcp/setup_probe_tools.rs` module rather than growing
  `setup_tools.rs` (already past 400 lines).

**Why.** Hard-coding `clearance_z: Height::fixed(10.0)` and
`target: [0, 0, 0]` blocked posting on plain box stocks (whose bottom is
Z=0), and copying `set_wcs` once at creation silently emitted `G10 L2 P<old>`
into the wrong work offset if `SetSetupWorkOffset` later changed the setup.
Using `OperationMeta::setup_work_offset_probe` avoids breaking or deleting
existing projects' user-made probe operations while giving `SetSetupWorkOffset`
an unambiguous operation to keep in sync.

**What was considered and dropped.**

- Matching any `OpParams::Probe { set_wcs: Some(_), .. }` in `find_setup_probe`
  and documenting the takeover: dropped because turning off the checkbox on
  an existing project such as `probing/probe-face` would delete a user's
  hand-built probe operation.
- Saving `setup_work_offset_probe: true` at unconditional `PROJECT_VERSION` (88):
  dropped because a pre-PR v88 reader accepts the file, drops the unknown
  field, and on resave/reopen `SetSetupWorkOffset` leaves `set_wcs` out of sync
  so Fanuc posts `G57` + `G10 L2 P3` (G56) silently without warnings. Stepping
  conditionally to v101 makes older readers reject the file safely while leaving
  legacy and user-probe files at their existing version.
- Deriving `set_wcs` only at post time without updating `OpParams::Probe`:
  dropped because the operation inspector and `get_job` would display a
  stale `set_wcs` after `SetSetupWorkOffset`, and `generate` would keep the
  old stamp and report nothing to regenerate.
- Keeping `Probe` parameters fixed at `[0, 0, 0]` / `Z10` and requiring
  manual `edit_operation` before posting: dropped because enabling the setup
  checkbox must yield a valid, postable probing step out of the box.

**What it would cost to change later.** Removing `setup_work_offset_probe`
is localized to `OperationMeta`, `OperationDto`, `setup_probe_wire.rs`,
`setup_probe.rs`, `setup_wcs.rs`, `edit.rs`, `setup_op.rs`, and `posting.rs`
(if `PROJECT_VERSION` later moves past 88, the compile-time assert in
`setup_probe_wire.rs` requires updating the v101 migration/normalization map).
Changing the default probe pattern (e.g. a corner or boss probe) only requires
updating `SetSetupProbeWorkOffset::new` and any tests asserting default
parameters.
