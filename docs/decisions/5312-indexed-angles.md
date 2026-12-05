## #5312 - A 3+2 section on a non-RTCP AC trunnion is judged on the A and C its script indexes to

**What was decided.**

- A post script declares `trunnionIndexedAngles = true` to say that it posts each indexed (3+2) section of a non-RTCP
  AC table-table trunnion at the A and C of one rule, `kinematics::indexed_angles`
  (`crates/post/src/kinematics/indexed.rs`):
  - the tool axis from the stream's A, B and C letters;
  - tilted when it is off Z or states a C;
  - both A branches, and each A turn and C turn inside travel (one C turn in `[0, 360)` on a rollover C);
  - the pair nearest the pose the program last indexed to, in `|ΔA| + |ΔC|`, with the first of equal pairs kept;
  - an upright section at the zero offsets.
- `mach4.cps` declares it. `script_rotary/mach4_indexed.rs` pins the angles that the script posts against the rule:
  - 14 sections in one program, including both A branches, C past ±180, an upright section between tilts and the pole;
  - 8 machines: both signs, zero offsets 0 and (5, -20), and C with and without rollover.
  - Mutation: with the modal pose ignored, or with the last of equal pairs kept, the suite fails.
- `dialect::posts_indexed_angles` reads the flag. With the flag, the machine check (`app::machine::trunnion_index`,
  called from `trunnion_stroke`) judges a tilted section that is not simultaneous on that pose:
  - **Modal pose:** the rule over each section before the section, in program order and under the same script. The
    script indexes every section, so that is the pose of the section before. A section posted by another script
    starts a new program, so the modal pose is none.
  - **Rollover:** the script's `rolloverMode` option sets whether C rolls over. With the option at `auto`, the
    machine's C `rollover` sets it.
  - **Mount:** the setup's trunnion mount (#5007) is applied.
  - **Travel:** with no pose in travel, the section is refused by name, as the script refuses it. Otherwise, each point
    (arcs as chords) is judged against the X, Y and Z travel at that pose, with `kinematics::linear_breaches`.
- A script without the flag, and an upright section, keep the canonical judgment.

**Why.** On main, with `mach4.cps` on such a machine, any tilted 3+2 operation was named "states no B axis" and the
post was blocked. The check judged the stream's canonical `[A, B, 0]` letters, but the script indexes A and C itself.
The script's real pose and the X, Y and Z of the swing were never judged. A flag is used because another script may
write the canonical letters (review of #5219). The check can follow the script only where the script states its rule.

**What was dropped.**

- Running the script in the check to read its angles. That costs too much for each check, and it couples the check to
  JavaScript output.
- Judging every branch in travel. That is stricter than needed: the script picks one branch.
- Moving `mach4.cps` onto the Rust rule (removing its JavaScript solver). That is #4597's stage 3 and #3591. The
  parity suite holds the two in step until then.

**Tests.**

- `crates/app/tests/machine/ac_trunnion_index.rs`, over the trunnion of `ac_trunnion_swing`:
  - Mach4 with the slot tilted toward +X (canonical B 30) passes the check. On main it is named "B axis".
  - X travel ±5 names "the indexed pose ... puts X at", and the post is blocked.
  - A travel ±20 names "cannot index".
  - Mach4 without the declaration keeps "B axis".
  - The first three fail without the fix.
- `ac_trunnion_gate.rs`: `an_indexed_section_keeps_the_canonical_judgment` is removed, by design. A Mach4 3+2 section
  is now judged on its pose. The script without the flag keeps the old pin.

**Not done.**

- **Pattern copies:** a tilted section in a pattern folder, or a tilted section after one, is refused by name, not
  judged. Its copies leave a modal pose that this walk does not follow.
- **Program-order walk:** no app test has two sections whose branch differs with the modal pose. The rule's modal
  handling is pinned in the post suite.
- **Per-operation script options:** the check reads the setup's options only. `mach4.cps` reads `rolloverMode` once,
  in `onOpen`.
