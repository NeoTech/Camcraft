## #3643 - A boring bar in a bore states its overhang (nose face to cutting point)

**What was decided.**

- **Definition.** The overhang of a component in a round or Weldon bore is
  the distance (mm) along the bore's axis from the bore's nose face (the
  port frame's origin) to the composed cutting point (the CRP) of the
  stack. It is the same measure as a solid tool's stickout ("from the
  parent's port to the cutting tip"), so `Mount::projection_mm` keeps one
  meaning.
- **Who may state it.** A component that is not a solid tool, in a round
  or Weldon bore, that the cutting item descends from. A solid tool stays
  with the spindle chain. A non-solid child with `projection_mm` on any
  other port (a KM coupling, a seat) is still refused by the chain
  (`Stickout`).
- **A stated overhang wins over the stop.** With `projection_mm: Some(p)`
  the bar sits at `p`; with `None` it sits on the stated stop, as before.
  A stated stop then only bounds the overhang (the shank may not go past
  it, within the chain's 1e-6 mm). A through bore with no stop takes an
  overhang.
- **Several levels.** Each level is measured on its own bore, innermost
  first (a shift at an inner bore moves the cutting point rigidly). All
  stated projections are cleared before the first placement, because the
  chain refuses a projection on anything but a solid tool.
- **Every existing check reads the final composed transform** (off axis,
  too deep, off centre, wrong side, body past the edge, no body, the
  bands). An overhang seat is a seat like a stop seat.
- **Postcondition.** After the final placement the measured overhang of
  each stated seat equals the stated value within 1e-9 mm, or the stack is
  refused (`BarOverhang`, "cannot be measured along this bore"). It is a
  second line (it shares the chain's arithmetic), not the only pin.
- **Refusals by name.** A non-finite overhang: the chain's
  `NonFinite { what: "projection_mm" }`, raised before any placement. 0 mm
  or less, no shank left in the bore, past the stop: the new
  `LatheAssemblyError::BarOverhang` with the bar, the holder, the port and
  the value.
- **The loader.** A lathe-held tool's stack is judged by the spindle chain
  with each bar overhang cleared (`without_bar_overhangs`): for a stack
  with none that is the same input as before, so every file that opened
  still opens. A stack with a bar overhang (a class no file held before)
  must also resolve with the lathe resolver, else the file (or the
  `.camtools` import) is refused by the tool's name; a lathe-held groove,
  thread or form stack with a bar overhang is refused there by name. The
  loader is not strict for old lathe stacks: a file saved before the
  stop rule may hold a stack the lathe resolver refuses today, and it opens
  with its saved records.
- **A retype away from Turning is refused while the stack states a bar
  overhang** (review blocker of head a3778a27, coordinator decision). Only
  the lathe resolver of a turning tool reads the overhang; a retype to
  Groove, Thread or Form (the lathe resolver refuses them) or to Bore (not
  lathe-held, so the loader's spindle check refuses the projection) would
  save a project that does not open again. `ChangeTool` refuses it by name;
  the user seats the bar on its stop or detaches the stack first. A
  stop-seated stack retypes as before. Dropped: deriving the stack again on
  a retype (a larger change of the retype path).
- **The no-shank check has the chain's tolerance**: the shank must stay
  more than 1e-6 mm in the bore (the same tolerance as the past-stop check),
  so 1e-12 mm of grip is refused.
- **The MCP view of a turning tool** is read through the lathe resolver: a
  `lathe` block (orientation, nose radius, tip, seats with overhang, depth
  in the bore and stated), `gauge_len` 0, `cutting` the inscribed circle
  and the nose radius, and node frames in the root's frame. It used to
  report spindle numbers for a lathe tool. A lathe-held grooving,
  threading or form tool keeps the old view (the lathe resolver does not
  take it yet). A turning stack that opens but that the lathe resolver
  refuses (an old file whose sleeve states no stop) now gives
  `get_tool_assembly` a named refusal, where main returned the chain view:
  a visible refusal, never wrong data.
- **The stack row** shows the overhang of the innermost bore seat and its
  ratio to that part's round shank diameter (information only, never
  refused). The field's hover text names the overhang for a lathe tool.

**Why.** In a shop the overhang is the value the setter chooses and
measures; most boring-bar sleeves are through bores with no stop, so those
stacks could not be assembled at all. The overhang moves the sleeve
relative to the tip, so it feeds the clearance bands (safety floor). The
CRP, not the nose centre, is what a setter measures with a scale, and it
does not move when the nose radius changes.

**Provenance.** Our own design over the public ISO 13399 roles (MCS, CSW,
the cutting reference point), the DIN 69880 (VDI) shank and the LinuxCNC
lathe orientation chart. Overhang as nose face to cutting edge is general
shop usage and public tooling handbooks. No vendor source or file
consulted.

**Considered and dropped.**

- More reasons on `SleeveSeat`: its text ("has no seat") is wrong for a bar
  that states one, and it carries no number.
- Requiring a stated overhang and a stated stop to agree: it would make
  the field useless on a stopped sleeve.
- A refusal of a short grip or a long overhang ratio: handbook
  recommendations, not geometry; a refusal would block valid setups. The
  warning is a follow-up issue.
- A project version step: no key is added; an older build refuses a file
  with a bar overhang by the tool's name (its loader runs the spindle
  chain), it never misreads it (#3369 precedent).
- A strict loader for every lathe stack: it would make files saved before
  the stop rule unopenable.

**Recorded points (findings, not rules).**

- The stack-row part swap (`projection_mm = was.projection_mm.or(..)`) now
  carries a stated bar overhang to a replacement part. It is offered only
  when the whole stack resolves, so it is safe.
- A hand-edited file that changes `projection_mm` keeps the file's stored
  tool record and lathe body (open never derives). That hole exists for
  every stack field today. For the new class the strict load check could
  also compare the tip and the turning record with the file's and refuse a
  mismatch; not done here.
- A valid stack cannot branch: a coupling sits only on the one port of an
  adaptive item and a seat takes only an insert, so every bore seat lies on
  the cutter's path. The "this component does not carry the cutting point"
  refusal stays as a guard; plan test 15 pins the structural fact (a
  component in the bar's seat is refused by the chain's fit check).
- Plan test 18 (a stack that opens today opens identically) is a save,
  open and save of a stop-seated sleeve stack with the same rows, record,
  body and stack and a byte-stable text, plus the tools-crate pin that the
  loader helper returns such a stack unchanged; no golden text from main
  is committed (the writer is unchanged).
- `GENERATOR_OUTPUT_VERSION` stays: generator output for unchanged inputs
  does not change (the stop path is the same code with the same numbers,
  pinned by the side sweep).

**Cost to change later.** The overhang is the existing `projection_mm`
key, so a change of its meaning would need a file version step. The
refusal texts are in `lathe_assembly_overhang.rs` and
`lathe_assembly_error.rs`.
