## #4511 - A setup-change stop cancels G43.4 before its lift

**What was decided.** The Fanuc post writes `G49` before the Z lift of
an M0 or M1 setup-change stop, in the same order as its Go-home path.
Doosan DNM already wrote that order; no change was needed there. The
sibling mill posts (Haas, Mazak) never arm `G43.4`, so they have no
setup-change TCPM order to correct. A safety review found that the
bare `G49` had no guard: a stream ending at the cut, with no clearance
rapid, posted the cancellation and the reference return without a
warning. The rule now has one guard. The pin posts a tilted section,
then an M0 and an M1 stop; it reads the program text to prove that
`G49` precedes the single lift and that the next preamble lifts no
second time. Two more pins refuse a missing clearance exit and a
machine with no installation declaration, each by name and with no
program.

**The research answer.** A bare `G49` can move Z on these controls.
It is not a pure mode bit. Confidence is HIGH for FANUC-series
controls and MEDIUM for Doosan DNM, which uses a FANUC-family control
but whose public documents do not describe TCP cancellation.

- FANUC Series 30i-MODEL A, *Tool center point control for 5-axis
  machining*, Additional Manual A-79348E, "Tool behavior at startup
  and cancellation": "When tool center point control is started
  (G43.4/G43.5) or canceled (G49), the tool moves by a tool offset
  value." The same manual's cancellation format accepts axis words
  (`G49 IP_`): the tool control point has an end position. Public:
  http://www.cncmanuals.com/fanuc/609/series-30i-model-a-tool-center-point-control-for-5-axis-machining-additional-manual/page/29
- Sharp Industries SVX500 operator manual (a FANUC-equipped machine),
  p.458, TCP note 3: on cancellation, the TCP coordinate system must
  switch back to the regular one and "the moving of the tool axis may
  collide with other objects"; setting parameters 5006 and 11260 can
  make only the coordinate display change. So the motion depends on
  machine parameters that a `.mch` file does not state. Public:
  https://sharp-industries.com/wp-content/uploads/2020/08/Operation-manual-SVX-500-Fanuc.pdf
- FANUC 30i/31i/32i *Common to Lathe/Machining Center Users Manual*
  B-63944EN/02, Safety Precautions, warning 12: a machine-coordinate
  command or a reference-position return in compensation mode
  temporarily cancels the compensation and gives unexpected machine
  behaviour; cancel compensation before such a command. Public:
  http://www.cncmanuals.com/fanuc/773/30i-300i-300is-ma-31i-310i-310is-ma-a5-32i-320i-320is-ma-common-to-lathe-machining-center-users-manual/page/10

The public sources settle that a `G49` *can* move the tool. They do
not settle the direction or distance for an individual installation:
that depends on the tilt, the tool offset and parameters 5006/11260.
We do not claim certainty for any one machine. A lift that is legal
under TCPM is the control's own tool-axis-direction retract (FANUC's
parameter-set retract amount and the `TRESC` signal with a `G10.6`
retract position), not a `G28` reference return. A post cannot emit
that procedure: it needs installed PMC signals and parameters that
the machine file does not state. Tip clearance alone does not prove a
safe envelope for that motion. The post therefore writes `G49` at a
setup-change stop only when both facts are established: the section's
last move is a rapid to its stated clearance plane with the tilt held,
and the machine declares `tcp-cancellation-verified` in
`controller.identity.installed_options`. The post refuses the program
by name and writes no NC file when either fact is missing. Where the
declaration is absent, the operator must use the control's own TCP
retract; the post does not invent one.

**Why.** A `G28` while `G43.4` is armed is a reference return in
compensation mode. FANUC warns against it. The Go-home path and the
#4341 tool-change lift already cancel first. The setup-change branch
was the one path that omitted the cancellation after a tilted
section. The added guard makes the three stop paths agree without
assuming a cancellation envelope that the post cannot measure.

**Considered and dropped.** Reordering to lift first, then `G49`,
keeps the old alarm risk from the reference return. Writing a
tool-axis retract instead of `G49` needs machine parameters we cannot
read, so it would guess. Refusing every tilted setup-change stop
would reject legal programs. The guard refuses only where the exit
pose or the declaration is missing. An option on the post cannot
serve here: the behavior depends on the installed control, so the
declaration lives in the machine file beside the other installation
facts. Doosan needed no edit: its `afterOp` already writes `G49`
before the lift.

**Cost to change later.** The rule is one guard in Fanuc's `afterOp`
and one state hook in `onRapid`. The tests read program text and the
named refusal; they build no goldens and add no machine schema.
Changing the order again means updating the pin and this record. No
new dependency is added.

**Not exercised.** No G-code was run on a FANUC or Doosan control.
No machine parameter for TCP cancellation was read from a real
installation. The tool-axis retract named above is reported from
public manuals, not implemented here.
