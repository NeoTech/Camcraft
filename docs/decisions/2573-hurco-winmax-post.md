## #2573 - Hurco WinMax (NC) ISNC post and Hurco VM10i machine

Sources: public Hurco WinMax Mill NC Programming Manual (`704-0116-101`),
`support.hurco.com` ISNC G-code/M-code reference pages, and the public Hurco
VM10i VMC specification sheet. Behaviour only; Conversational programs and the
older BNC dialect (`G70`/`G71`) are out of scope. No vendor post or code was
consulted.

- **Decided:** Emit `G21`/`G20` on its own line (`programUnits = "mm inch"`,
  `endUnits = "G20 G21"`), emit `G90 G17 G94 <wcs> G40 G49 G80`, and omit
  `G91.1`.
  **Why:** WinMax ISNC uses `G20`/`G21` (BNC uses `G70`/`G71`) and has no
  `G91.1`/`G90.1` word because `I/J/K` arc centers are unconditionally
  incremental from the arc start point.
  **Dropped:** Emitting `G91.1` (undocumented on WinMax ISNC and rejected by
  strict controls).
- **Decided:** Format dwell `P` as decimal seconds (`P0.5`, `P1.`) on `G04`,
  `G82`, and `G89`; refuse non-zero dwell by name on `G73`, `G83`, `G84`,
  `G84.2`, `G84.3`, `G85`, and `G86`.
  **Why:** In Hurco WinMax ISNC, a decimal `P` always means seconds, regardless
  of the machine's *Least Dwell Units* parameter (`0.001` vs `0.0001`). Integer
  milliseconds would change duration depending on control settings. Cycles
  without a documented dwell parameter refuse rather than dropping `P`.
  **Dropped:** Integer millisecond `P` words.
- **Decided:** Emit `G84.2` (right-hand) and `G84.3` (left-hand) for rigid
  tapping (`CycleType::Tap`), refusing `machine.rigidTapping === false` by name;
  emit `G84` for `CycleType::FloatingTap`.
  **Why:** WinMax ISNC defines `G84.2`/`G84.3` directly for synchronized rigid
  tapping and plain `G84` for floating tap holders, preventing silent rigid
  tapping on machines without it.
  **Dropped:** Pairing `M29` with `G84` for rigid tapping.
- **Decided:** Support `G54`..`G59` (1..6) and 93 auxiliary offsets
  `G54.1 P1`..`P93` (`workOffsetMax = 99`), refusing `> 99`; limit probing
  `G10 L2` updates to `P1..P6`.
  **Why:** Matches WinMax ISNC's 99 documented work coordinate offsets and
  `G10 L2` `G54`..`G59` range.
  **Dropped:** 254-offset Fanuc/LinuxCNC expansion beyond documented WinMax ISNC
  limits.
- **Decided:** Check `#3020` after every `G31` move. Touch moves require
  `#3020 = 1`. Guard moves require `#3020 = 0`.
  **Why:** Hurco documents this variable as the contact status of the move.
  The check applies in both inch and millimeter output.
  **Dropped:** Comparing the skip position with the expected contact position
  to determine whether contact occurred.
- **Decided:** Read the active source offset from `#2501..#2599` for X,
  `#2601..#2699` for Y, and `#2701..#2799` for Z before the probe update.
  **Why:** The [Hurco NCPP variable summary](https://support.hurco.com/wp-content/uploads/hurco_mill/NC_Programming/NCPP_Variable_Summary.htm)
  documents these registers and `#3020`. Each axis has six standard offsets
  followed by 93 auxiliary offsets. The source offset can differ from the
  `G10 L2` target.
  **Dropped:** Fanuc offset registers and a register stride of 20.
- **Decided:** Use `.nc` extension, note smoothing asks once (`SMOOTHING NOT
  WRITTEN - G05.2/G05.3 REQUIRE NC OPTION`) without emitting `G05.2`/`G05.3`,
  and add `hurco-vm10i.mch` (660 x 406 x 508 mm symmetric program-frame travel,
  28,000 mm/min rapid/feed, 12,000 RPM 11 kW CAT40 spindle with
  `rigid_tapping: true`, 24 tools, `Flood M8` / `Mist M7`, `safe_retract: 0.0`,
  `coordinate_rotation: true`).
  **Why:** WinMax Program Manager recognizes `.nc` natively (ISNC Save-As
  defaults to `.fnc`). `G05.2`/`G05.3` require optional NC Productivity Package
  support on the control.
  **Dropped:** `.fnc` default file extension and silent `G05.2` output.

**Simulator verification pending (PR #2646, latest review finding 2):**
No simulator access, load results, or path comparisons are available in this
session or on issue #2573. Programs were not checked on the community
owner's WinMax `09.01.393.30` simulator or on a physical Hurco machine.
Issue #2573 remains incomplete until each open dialect question has a short
program checked in that simulator. The issue must record the load result and
the comparison with the CamCraft path. Local tests do not replace these checks.

Cost to change later: low (`assets/posts/hurco-winmax.cps`,
`assets/machines/hurco-vm10i.mch`, two registry entries in
`crates/app/src/posting_files.rs`, and the test goldens).

- **Decided (PR #2646 conflict fix):** Retain `linuxcnc.cps` and
  `hurco-winmax.cps` in the cycle-hop matrix. Set its array length to eight.
  **Why:** Both additions are compatible. Each post needs the cycle-hop checks.
  **Dropped:** Choosing only one side of the merge conflict.
  Simulator evidence remains pending. No new load results or path comparisons
  were supplied for this fix.

- **Decided (tester report, 2026-11-25):** Write no `G43 H` by default. The
  option `toolLengthOffset` (default off) writes `G43 H<tool>` after each
  `T M6`. With the option on, a tool number outside 1..200 is refused by name.
  **Why:** The tester's WinMax simulator stopped at `G43 H562`. Hurco's online
  help (Tool and Radius Offsets (G40-G49)) says that with no `G43`/`G44` and no
  `H` word, the control takes the tool length from the Tool Setup screen. It
  also gives the `H` range as `H00` to `H200`. `G49` keeps the Tool Setup
  length (same page, offset table), so the safe start line keeps `G49`.
  **Dropped:** `G43 H<tool>` as the default; writing an `H` word above 200.
- **Decided:** `retractAlongToolVector` (default off) writes `G00 M140` at the
  end of each operation. The next X/Y traverse then states its Z first.
  `shortestRotaryPath` (default off) writes `M126` after the start line and
  `M127` before `M30`.
  **Why:** The tester's 2019 WinMax uses `G0 M140` after each operation and
  `M126` in the preamble. The online help (Program Functions) documents
  `M140 [L] [P]` (non-modal, no `L` retracts to the machine limits) and
  `M126`/`M127`. The 2010 manual (704-0116-310, pages 5-13 and 5-19) says that
  both work only on the VMX42 SR. Thus the default output does not use them.
  **Dropped:** `M140` or `M126` in the default output; `M31` (rotary encoder
  reset), which a 3-axis post does not need.
- **Deferred:** Tool pre-staging (`T110 M6`, then `T104` on its own line). The
  online help (Program Functions, "M6 Initiates Tool Change") and the 2010
  manual (page 4-1) confirm that a `T` word without `M06` pre-fetches the tool
  when that parameter is Yes. When it is No, a `T` word alone changes the tool.
  The post also cannot know the next tool: `programTools` is sorted by number,
  not by tool-change order. Follow-up issue #4113 holds this work.
- **Decided (review fix round 3):** A tap feed (`G84`, `G84.2`, `G84.3`)
  keeps three mm or four inch decimals. A tap whose written `F` and `S` do not
  hold the pitch to 0.01 percent is refused by name. Each feed that writes as
  `F0` is refused by name.
  **Why:** The control cuts the pitch `F / S`. A 0.3 mm tap at 115 rpm posted
  `F35` for 34.5 mm/min, a 1.45 percent pitch error. This is the rule of
  `fanuc.cps` (#3699).
  **Dropped:** more decimals on each feed word, which moves recorded programs.
- **Decided:** A left-hand floating tap is refused by name.
  **Why:** Hurco's online help (Special Program Support, tapping) says that
  `G84` taps clockwise, also after `M4`. The post wrote `S.. M4` and `G84`.
  The left-hand rigid tap (`G84.3`) stays.
  **Dropped:** a left-hand floating cycle word. Its form was not checked on a
  control.
- **Decided:** `G41`/`G42` with a tool number outside 1..200 is refused by
  name.
  **Why:** Hurco's online help (Tool and Radius Offsets (G40-G49)) gives 200
  radius registers, and a `D` word overrides the Tool Setup radius.
  **Dropped:** `G41`/`G42` with no `D` word for a high tool number. That form
  was not checked on a control.
- **Decided:** The probe tolerance is rounded down at the output step (four
  inch decimals). A tolerance that writes as zero is refused by name.
  **Why:** Inch output wrote `LE0.001` (0.0254 mm) for a 0.013 mm tolerance.
  A written limit must not be wider than the stated limit.
- **Decided:** A probe branch target is the bare word `N9001`..`N9999`, with
  no sequence number before it. A sequence number that reaches 9001 continues
  at 10000.
  **Why:** With sequence numbers on, a block number could be equal to a
  `GOTO` target. The control could then branch to the wrong block.
  **Dropped:** a refusal of sequence numbers in a program that probes.
- **Decided:** `block()` appends `explain(words)` when the complete line fits
  in 80 characters. The words that the shared table does not know (`G84.2`,
  `M140`, `M126`) get no comment.
  **Why:** The post declares `explains = "paren"`, but Explain G-code had no
  effect.
- **Decided:** `hurco-vm10i.mch` states the tool count, the spindle mount and
  the default holder in the root `tooling` table, where the parser reads them.

- **Decided (review fix, 2026-11-30):** Seat the first TOUCH or GUARD at its
  stated start. Raise to clearance, move X/Y, then descend to the start Z.
  **Why:** Seating at the target skips the approach and changes the probe path.
  **Dropped:** An X/Y rapid to the probe target before the G31 move.
  Cost to change later: low; two hooks and their shared stream pin.
- **Decided:** State once per section that the wear D register holds only the
  wear delta. Put the note before the first wear engagement.
  **Why:** The wear stream is already a cutter-centre path. A full radius in
  the register would apply the radius again.
  **Dropped:** Silent wear engagement or a note on normal control compensation.
  Cost to change later: low; one note guard and its stream pin.
