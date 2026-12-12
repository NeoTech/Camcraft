## #5556 - LinuxCNC pallet change (`M60`) between setups

**What was decided**

- Added `controller.pallet_changer: bool` (`Machine::pallet_changer: Option<bool>`) to the machine definition, parser, machine editor grid, and post JS `machine.palletChanger` property (absent or `false` means no pallet changer).
- Added `SetupDef::pallet: Option<String>` (persisted additively in `SetupDto::pallet`, edited via `SetSetupPallet`).
- When consecutive setups in the same posted mount sit on different pallets (`setup::pallet(a) != setup::pallet(b)`), `posting_setup_change` emits `PARAM PalletChange "<next pallet>"` even when `BetweenSetups::Continue` is chosen.
- In `assets/posts/linuxcnc.cps`, `afterOp()` runs after `M9` (coolant off) and `M5` (spindle off):
  - If `machine.palletChanger` is not `true`, it refuses the post with a diagnostic naming `controller.pallet_changer`.
  - Otherwise it emits a safe retract (`liftZ()`, i.e. `G53 G0 Z...`), `(MSG, PALLET CHANGE - NEXT: <setup> (pallet <p>))`, and `M60`, and clears `loadedTool`.

**Why**

Per the LinuxCNC G-code and M-code reference, `M60` performs a pallet shuttle exchange and stops the running program temporarily (regardless of the optional stop switch). Placing `M60` inside `afterOp()` guarantees spindle and coolant are already stopped (`M5`, `M9`), and `liftZ()` guarantees machine-coordinate Z retract before the shuttle moves. Emitting `M60` directly (without a redundant `M0`/`M1`) matches `M60`'s built-in program stop.

**Considered and dropped**

- Requiring `M0` before `M60`: dropped because LinuxCNC `M60` already stops the program; adding `M0` would force two operator cycle-starts per pallet change.
- Emitting `M60` silently when `controller.pallet_changer` is unstated: dropped per the Prime Directive and unstated-limit law; a machine without `controller.pallet_changer: true` must refuse by name.

**Cost to change later**

Low and local to `crates/post/src/machine/`, `crates/app/src/posting_setup_change.rs`, and `assets/posts/linuxcnc.cps`. Adding pallet-number words (`M60` vs custom M-codes) later can extend `controller.pallet_changer` without breaking `SetupDef::pallet`.
