## #4522 - Mach4 post: G80 in the start block and a safe-start block for each section

**What was decided.**
- The start block of `mach4.cps` is now `G90 G94 G91.1 G40 G49 G80 G17 G64`. G80 is
  the new word.
- Each section now writes `G17 G90 <offset> G40 G80` as its first G-code block. The
  block comes before the spindle stop, the safe retract and `T<n> M6`. It replaces the
  old `G90 <offset>` block that came after `G43 H<n>`.

**Why.**
- The Mach4 Mill G-code Programming Guide gives a safe-start block that includes G80.
  It tells you to use it at the program start and at each tool change. Mach4 keeps the
  canned cycles in a modal group of their own (the Lathe guide calls it group 16). A
  G00 or a G01 does not cancel a cycle there. A cycle that MDI or a stopped program
  left active can make the first move drill.
- The block comes before `T M6` for two reasons. The M6 macro of the control can move
  the machine. A restart at a tool change starts from that line. The same order is in
  `mach3.cps` and `fanuc.cps` (#4346), which write their safe-start blocks before the
  tool change.
- The block is in each section, not only at a tool change. A restart at an operation
  that keeps its tool also needs the plane, the offset and the cancels. The Mach3 and
  Fanuc posts write it in each section too.

**Considered and dropped.**
- A safe-start block after `G43 H<n>` (the place of the old `G90 <offset>`). It leaves
  the M6 macro and the safe retract to run with a cycle that is possibly active.
- G49 in the per-section block. A later tool change then needs the Z lift before G49
  (#4341). `G43 H<n>` follows each `T M6`, so G49 adds nothing there.

**Cost to change later.** Small. The words are in one block of `startPreamble()`. A
change regenerates the Mach4 goldens (`WRITE_GOLDEN=1` in `conformance`,
`script_goldens recorded_streams::` and `script_wcs wcs_flip_dialects::`).
