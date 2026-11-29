## #3244 - Mikron WF3 DCM (LinuxCNC): no rigid tapping in the shipped file

**Decided.** The shipped `mikron-wf3-dcm-linuxcnc.mch` states
`spindle.rigid_tapping: false`. The LinuxCNC post refuses `G33.1` by name
on this machine, and the program gate (`tap_gate`, #786) refuses a rigid
tap cycle by name. A floating-holder tap passes the program gate. The
LinuxCNC post does not post it yet: the post refuses each program for this
machine at the manual tool change check (#4085, next entry). When #4548
lands, a floating-holder tap posts as `G84`.

**Why.** The review of PR #3982 read the published HAL of the retrofit
(`paulsvc/linuxcnc-mill2-config`, `mill2.hal` lines 255-281 and
`custom.hal` lines 61-64 at `ea22af1a`). The spindle index signal goes to
motion and to the spindle PID only. It does not go to the encoder's
index-enable pin. `G33.1` waits for the encoder to clear the index request
before the synchronized move starts. On this HAL nothing is shown to clear
that request, so the tap is not known to be safe. A refusal is safe; a wrong `G33.1` is
not (Prime Directive).

**Dropped.**
- Keep `rigid_tapping: true` (the owner asked for rigid tapping on
  #3244). Dropped: no evidence in the published configuration that the
  index path supports `G33.1`.
- Omit the key (unstated). Dropped: the post would still refuse `G33.1`,
  but the program gate would say nothing. A stated `false` gives the
  refusal earlier and by name.

**Cost to change.** One line in the machine file and two test asserts.
When the machine owner connects the index-enable pin, the file can state
`true` again, with the HAL lines named in the PR.

## #3244 - Mikron WF3 DCM (LinuxCNC): keep `tool_change: manual` under the manual tool change law

**Decided.** The machine file keeps `tooling.tool_change: "manual"`. After
the merge of main, the manual tool change law (#4085,
`camcraft_post::post::manual_change`) refuses each LinuxCNC program for
this machine by name, because `linuxcnc.cps` does not declare
`manualToolChange`. The pinning test asserts that refusal. A follow-up
issue owns LinuxCNC support for a manual tool change.

**Why.** The published `mill2.hal` (lines 339-348) connects the M6 request
to `hal_manualtoolchange`, so this control stops at M6. But the generic
LinuxCNC post serves other configurations, and in some of them the
tool-change request loops back with no stop. A declaration in the post is
a post-logic change under the safety floor. It is not a review fix of a
machine-file PR.

**Dropped.**
- Remove `tool_change` from the file (unstated). Dropped: it hides a true
  fact to pass a safety law.
- Declare `manualToolChange = ["manual"]` in `linuxcnc.cps`. Dropped here:
  it changes the post for every LinuxCNC machine and needs its own review.

**Cost to change.** When the follow-up lands, the Mikron test changes from
the refusal to a posted program with the stop.

## #3244 - Mikron WF3 DCM (LinuxCNC): the 400-line rule in the touched files

**Decided.** The Mikron test is in its own file,
`crates/app/tests/machine_library/mikron_wf3.rs`, a submodule of the
`machine_library` suite (#3187). `machine_library.rs` does not grow. The
shipped machine inventory test moves verbatim from `machine.rs` to
`crates/app/tests/machine/shipped_inventory.rs`, so `machine.rs` gets
smaller, not larger. `crates/app/src/posting_files.rs` keeps its two
registry rows (the `MACHINES` table and the `embedded` match).

**Why.** A new machine must be in the registry to ship, and the registry is
in `posting_files.rs`. Issue #2949 removes those tables, and #3461 makes the
registry rows conflict-free. A split of the registry in this PR would
duplicate that work.

**Dropped.**
- Split `posting_files.rs` here. Dropped: it changes the asset lookup of
  every post and machine, outside the scope of one machine file.
- Keep the test in `machine_library.rs`. Dropped: the file goes past the
  400-line limit.

**Cost to change.** None. The test names and the test count do not change.
