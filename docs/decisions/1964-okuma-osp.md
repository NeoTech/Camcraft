## #1964 - Okuma OSP 3-axis milling post (`assets/posts/okuma-osp.cps`)

**What was decided.**

1. Added a single clean-room 3-axis milling post `assets/posts/okuma-osp.cps`
   (`"Okuma OSP"` in `BUILTINS`, extension `.min`) with a `control` variant
   property covering `p200m` (default), `p300m`, `e100m`, and `u100m`.
   OSP-P500 is refused by name until its programming manual is verified.
2. **Work offsets (`G15 H1`..`G15 H200`).** Setup names `G54`..`G59` map 1:1
   through CamCraft's 1-based `workOffsetIndex` contract to `G15 H1`..`G15 H6`
   (a CamCraft mapping choice, not a control equivalence; on OSP, `G54`..`G59`
   are tool length offsets and are never written as work offsets). Offsets
   1..20 are standard; offsets above 20 require `controller.work_offset_max`
   in the machine file (up to 200 on P200M/P300M/E100M, up to 100 on U100M).
   `H0` is never emitted as a work offset.
3. **Tool length offsets and safe retract (`G56 Z.. H<n>`, `G53`, `G15 H0` /
   `G30 Pn`).** `G53` cancels tool length offset only and is never paired with
   a `Z` word on the same block. Default `safeRetract = "G15H0"` emits `G53`,
   then `G15 H0`, then `G00 Z<machine.safeRetractZ>`, refusing any named
   machine that omits `safe_retract` (following `sinumerik_safe_retract.rs`).
   An explicit `safeRetract = "G30"` option uses `G30 P<1..32>` when the user
   has verified the builder's stored home position. `G28` and `G43` are never
   emitted.
4. **Units (`G20`/`G21` checks, `writeUnitCode`, `endUnits = "note"`).** The
   program unit comes from the document (`postOptions.Units`, never reading
   machine file units). `writeUnitCode` defaults to `true` so `G21`/`G20`
   alarms on a control parameter mismatch (P200M p. 57). Because `G20`/`G21`
   are checks and cannot switch units at program end, `endUnits` is `"note"`.
5. **Fixed cycles and synchronized tapping.** Cycles `G81`/`G82`/`G73`/`G83`/
   `G85`/`G86`/`G89` and synchronized tapping `G284`/`G274` emit `G71 Z<clear>`
   before `M53` (default) or `M54`, and restore `M54` at section end. Because
   `G80` executes `M05` on OSP (P200M p. 120), the post restarts `S.. M03/M04`
   after `G80` before any subsequent cycle or cut. `G284`/`G274` supports
   `tapFeedMode = "G94"` (default, feed per minute = `S * pitch`, verified to
   0.01%) and `"G95"` (feed per revolution = pitch, restoring `G94` after
   `G80`), and refuses when `machine.rigidTapping === false`. Whether a given
   OSP installation expects `G284`/`G274` `F` in `G94` feed/min or `G95`
   pitch/rev (`5020M-ST p. 282`; `P300-PB p. 123`) is to be confirmed during
   the first air-cut report. `G86` bore is refused under a reverse spindle
   (`M04`) because OSP `G86` restarts clockwise `M03` after retract (`P200M
   p. 139`).
6. **Same-tool skip and optional VTLCN guard.** Consecutive operations on the
   same tool omit duplicate `T<n> M06` while re-applying `G15 H<n>` and
   `G56 Z.. H<n>`. The optional `IF [VTLCN EQ <n>] N<label>` guard defaults to
   off, is refused in `operationMethod = "S"`, and requires explicit
   `User Task 2` in `controller.identity.installed_options` (refused whenever
   `installed_options` is absent, unknown, or omits User Task 2).
7. **Scope boundaries.** 4th/5th-axis rotary and tilted moves, probing
   operations (follow-up `#1975`), and Super-NURBS smoothing (`#1972`) are out
   of scope and refused cleanly (or noted for smoothing). `explains` and
   `probeAxisInversion` are omitted.

**Why.**

All four OSP machining-center generations share the same core 3-axis words
while differing in work-offset and H/D register limits; one post with a
`control` variant option avoids four duplicated scripts while still enforcing
each control's register caps. Using `G15 H0` + `G00 Z<safeRetractZ>` avoids
both the `G53 Z0` plunge hazard and assuming an unverified `G30 P1` builder
home position.

**What was considered and dropped.**

- Four separate `.cps` files (one per OSP generation): dropped as unnecessary
  duplication of identical 3-axis dialect logic.
- Emitting `G30 P1` by default: dropped because the dialect sheet notes
  `G30 Pn` axis order and position are builder-defined and unverified without
  an explicit machine/user choice.
- Reading `machine.units` to refuse inch documents: dropped because CamCraft's
  document-unit law (`program_units.rs`) prohibits posts from reading
  `machine.units`; emitting `G20`/`G21` unit-check words already makes the OSP
  control alarm on any unit-parameter mismatch.

**Cost to change later.**

Low. Adding OSP-P500 once its manual is verified is one variant row in
`variantInfo()`. Super-NURBS smoothing (`#1972`) and touch probing (`#1975`)
extend the existing `onParameter`/`onProbe*` hooks without breaking default
3-axis goldens.
