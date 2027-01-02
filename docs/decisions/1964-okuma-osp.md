## #1964 - Okuma OSP 3-axis milling post (`assets/posts/okuma-osp.cps`)

**Provenance note on citations.**

Because Okuma does not publicly publish its OSP programming manuals, the
publication numbers (`ME33-018-R10`, `ME33-015-R5`, `ME33-012-R2`,
`ME30-004-R1`, `LE37-006-R1`, and `ME51-021-R4`, whose printed cover title is
unconfirmed) and manual page citations referenced in `assets/posts/okuma-osp.cps`
and below come from the `#1964` dialect sheet (not from vendor posts or
directly verified PDFs). Additional OSP-P300M manual cross-check citations
(`ME12-022-R15`, `ME12-031-R5`, `ME12-014-R12`, `ME32-125-R17`, `ME33-022-R7`,
`ME32-128-R14`) come from the PR `#10131` manual comparison comment
(`#issuecomment-8246677149`).

**What was decided.**

1. **Single post with `control: "machine"` auto-detection.** Added one
   clean-room 3-axis milling post `assets/posts/okuma-osp.cps` (`"Okuma OSP"`
   in `BUILTINS`, extension `.min`) whose `control` option defaults to
   `"machine"` (matching `haas.cps` / `haas-lathe.cps`): it reads
   `machine.controller.identity.model` to select `u100m`, `e100m`, `p300m`, or
   `p200m` (defaulting to `p200m` when unstated), refuses `OSP-P500` until its
   manual is verified, and refuses an explicit `control` override that
   contradicts `controller.identity.model`.
2. **Work offsets (`G15 H1`..`G15 H200`).** Setup names `G54`..`G59` map 1:1
   through CamCraft's 1-based `workOffsetIndex` contract to `G15 H1`..`G15 H6`
   (a CamCraft mapping choice, not a control equivalence; on OSP, `G54`..`G59`
   are tool length offsets and are never written as work offsets). Offsets
   1..20 are standard; offsets above 20 require `controller.work_offset_max`
   in the machine file (up to 200 on P200M/P300M/E100M, up to 100 on U100M).
   `H0` is never emitted as a work offset.
3. **Tool length offsets, safe retract, generic `vmc.mch` warning, and `#9963`
   post-stop/`M06` re-lift.** `G56 Z.. H<n>` sets Z tool length offset; `G53`
   cancels length only and is never paired with `Z`. Machine Z0 is set per
   machine on OSP (`ME33-022-R7 p. 14`), so default `safeRetract = "G15H0"`
   refuses every machine (including an unnamed or absent machine) that omits
   `safe_retract` (following `linuxcnc.cps`, `#2303`). When the generic
   `vmc.mch` / `3axis-vmc.mch` template (`VMC 3-AXIS`, `safe_retract: 0.0`) is
   posted in `G15H0` mode, the post also writes a non-blocking in-program
   `WARNING GENERIC VMC SAFE_RETRACT Z0` header comment (using `note(...)`,
   not blocking `message(...)`, matching `sodick-wire.cps`) so the operator
   replaces the placeholder before cutting. Before `M06`, default `G15H0`
   lifts Z only rather than writing `G30 Pn` because `G30` carries two
   builder-dependent hazards: home-position order `0` skips moving that axis
   (which can leave Z low before X/Y, `ME32-125-R17 p. 236, 238`) and `G30`
   can move past travel limits (`ME33-022-R7 p. 24`), whereas on the three
   checked OSP-P300M machines (`GENOS M460-VE`, `ME12-022-R15 p. 189`;
   `M460V-5AX`, `ME12-031-R5 p. 180`; `MB-4000H`, `ME12-014-R12 p. 223`) `M06`
   moves to the tool-change position by itself. Optional `safeRetract = "G30"`
   lifts to `ClearancePlane` when below it before `G53` + `G30 P<1..32>` and
   states both `G30` hazards in the option descriptions and guide. Because
   those three manuals do not state where Z stands after `M06` (and after
   operator stops `M00`/`M01`), `zHome` resets after `M00`, `M01`, and `M06`
   so the post writes `G15 H0` / `G00 Z..` again before the next section's
   `G15 H<n>` and X/Y traverse (`#9963`). `G28` and `G43` are never emitted.
4. **Units (`G20`/`G21` checks, `writeUnitCode`, `endUnits = "note"`).** The
   program unit comes from the document (`postOptions.Units`, never reading
   machine units). `writeUnitCode` defaults to `true` so `G21`/`G20` alarms on
   a control unit-parameter mismatch (`P200M p. 57`). Because `G20`/`G21` are
   checks and cannot switch units at program end, `endUnits` is `"note"`.
5. **Fixed cycles, hop seating, and synchronized tapping.** Cycles
   `G81`/`G82`/`G73`/`G83`/`G85`/`G86`/`G89` and synchronized tapping
   `G284`/`G274` emit `G71 Z<clear>` before `M53` (default) or `M54`, and
   restore `M54` at section end. `cycleSeat()` enforces the `#994`/`#1028` hop
   law before cycles. Because `G80` executes `M05` on OSP (`P200M p. 120`),
   the post restarts `S.. M03/M04` after `G80` before any subsequent cycle or
   cut. `G86` bore is refused under a reverse spindle (`M04`, `P200M p. 139`),
   and zero-dwell `BACKBORE` maps to `G85` (`#2360`). `G284`/`G274` defaults
   to `tapFeedMode = "G94"` with 4-decimal inch / 3-decimal mm feed precision
   (matching `fanuc.cps` `tapFeed`, so common UNC/UNF/metric inch taps stay
   within 0.01%) and offers `"G95"` (restoring `G94` after `G80`), refusing
   when `machine.rigidTapping === false`.
6. **Dialect-sheet refusal items handled via drafted status / options rather
   than default refusals:**
   - **Tap `F` unit (`G94` vs `G95`) and synchronized-tapping option:** OSP-P300M
     manuals confirm both modes (`ME32-128-R14 p. 42`: `G94` = pitch times
     speed, `G95` = pitch per revolution). Because CamCraft's `.mch` schema
     tracks rigid tapping via `spindle.rigid_tapping` (and `conformance.rs`
     `tap_plate.nc` requires posting tapping on `vmc.mch`), the post defaults
     to `tapFeedMode = "G94"`, refuses when `spindle.rigid_tapping: false`,
     and notes that the installed synchronized-tapping option must be confirmed
     during the first air-cut report before the post moves from `drafted` to
     `supported`.
   - **Through-spindle coolant cleaning air (`M51`) and air blast (`M12` vs
     `M59`):** the three checked OSP-P300M machine manuals (`GENOS M460-VE`,
     `ME12-022-R15 p. 197-198`; `M460V-5AX`, `ME12-031-R5 p. 186`; `MB-4000H`,
     `ME12-014-R12 p. 276`) ask for machine-specific cleaning air (such as
     `M339` for at least 15 s) before `M06` so through-spindle coolant does
     not reach the taper. Because the cleaning-air M-code is machine-specific,
     the post does not hardcode `M339`; instead it writes an in-program
     `WARNING <M-code> THROUGH-SPINDLE COOLANT` comment before enabling
     through-spindle coolant (`M51` or a machine-defined code). For air blast,
     `M59` stays the fallback default when `machine.coolants` is absent, while
     `machine.coolants` overrides it for machines that use `M12` (the three
     checked OSP-P300M manuals: `GENOS M460-VE`, `ME12-022-R15 p. 127`;
     `M460V-5AX`, `ME12-031-R5 p. 122`; `MB-4000H`, `ME12-014-R12 p. 150`).
   - **Helical interpolation option (`P200M p. 52`):** CamCraft's conformance
     and recorded suites (`arcs.nc`) post `<360` deg helical moves on generic
     machines without `installed_options`; the post defaults to
     `helicalMode = "native"` (refusing `>= 360` deg helices) and provides
     `helicalMode = "refuse"` for controls without the helical option.
   - **Decimal-point input mode and dwell `INPUT UNIT SYSTEM` (`P200M p. 30-31,
     p. 53`):** CamCraft's `.mch` schema has no decimal-point or dwell-unit
     parameter field; the post always emits an explicit decimal point on every
     length, feed, and dwell word (in seconds) and notes in the guide that the
     control's decimal-point input mode and `INPUT UNIT SYSTEM` parameter must
     match before the first air cut.
7. **Same-tool skip and optional VTLCN guard.** Consecutive operations on the
   same tool omit duplicate `T<n> M06` while re-applying `G15 H<n>` and
   `G56 Z.. H<n>`. The optional `IF [VTLCN EQ <n>] NS<label>` guard defaults to
   off, emits letter-prefixed sequence names (`NS1`..`NS999`, at most 4 chars
   after `N`, so jumps work in both Method A and Method B per `ME33-022-R7
   p. 197`), is refused in `operationMethod = "S"`, and requires explicit
   `User Task 2` in `controller.identity.installed_options` (refused whenever
   `installed_options` is absent, unknown, or omits User Task 2).
8. **Scope boundaries.** 4th/5th-axis rotary and tilted moves, probing
   operations (follow-up `#1975`), and Super-NURBS smoothing (`#1972`) are out
   of scope and refused cleanly (or noted for smoothing). `explains` and
   `probeAxisInversion` are omitted.

**Why.**

All four OSP machining-center generations share the same core 3-axis words
while differing in work-offset and H/D register limits; one post with
`control: "machine"` avoids four duplicated scripts while automatically
enforcing the mounted machine's register caps. Refusing any unstated
`safe_retract` (including unnamed machines) and re-lifting after `M00`/`M01`/
`M06` eliminates both the `G53 Z0` plunge hazard and unverified post-stop Z
assumptions.

**What was considered and dropped.**

- Four separate `.cps` files (one per OSP generation): dropped as unnecessary
  duplication of identical 3-axis dialect logic.
- Emitting `G30 P1` by default or falling back to `Z0` when `safe_retract` is
  unstated: dropped because both `G30 Pn` axis order and machine Z0 are
  builder-defined on OSP.
- Refusing all tapping and helical moves unconditionally until `installed_options`
  lists them: dropped because CamCraft's built-in `vmc.mch` and conformance
  suite require posting `tap_plate` and `<360` deg helices; keeping the post
  in `drafted` state with explicit guide checks and option switches (`tapFeedMode`,
  `helicalMode`, `spindle.rigid_tapping`) preserves both safety disclosure and
  conformance coverage.
- Reading `machine.units` to refuse inch documents: dropped because CamCraft's
  document-unit law (`program_units.rs`) prohibits posts from reading
  `machine.units`; emitting `G20`/`G21` unit-check words already makes the OSP
  control alarm on any unit-parameter mismatch.

**Cost to change later.**

Low. Adding OSP-P500 once its manual is verified is one row in `variantTable()`.
Switching the default `tapFeedMode` after the first air-cut report is a
one-line default change. Super-NURBS smoothing (`#1972`) and touch probing
(`#1975`) extend the existing hooks without breaking default 3-axis goldens.
