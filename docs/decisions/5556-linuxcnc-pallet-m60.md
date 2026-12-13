# 5556: LinuxCNC pallet change between setups (M60)

## Decision
- Machine files state pallet-changer capability via `general.pallet_changer: true` (read dynamically from `machine.general.pallet_changer` in `assets/posts/linuxcnc.cps`).
- Setups/sections name their pallet via `PARAM Pallet <name>`.
- When `PARAM Pallet` is present on a machine without `general.pallet_changer: true`, `linuxcnc.cps` refuses with a diagnostic naming the pallet and `general.pallet_changer: true`.
- When consecutive sections have different non-empty `PARAM Pallet` values on a machine with `general.pallet_changer: true`, `linuxcnc.cps` stops the spindle (`M5` if on), turns off coolant (`M9` if on), retracts Z (`liftZ()`), emits `(MSG, PALLET CHANGE: <pallet>)`, and writes `M60`.

## Reference
- LinuxCNC G-code / M-code Reference: `M60` (Exchange Pallet Shuttle and Then Stop).
