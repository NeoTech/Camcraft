## #6762 part 1b - Rotary Flow: the tangential lead reaches the user

Part 1a (#6770) put the shared lead in the motion kernel and wired Rotary
Flow's kernel to it, but the operation passed `RotaryLead::None`. Part 2
(#7506) wired Rotary Guided and added the plumbing: the `pass_lead`
param, the file key, the doors, MCP and the Lead in / Lead out tab. This
part gives Rotary Flow the same plumbing, and turns on the shank-column
read for Flow's leads, as #7506's decision proposed. Stacked on #7506.

**What was decided**

1. **The same field, key and tab as Rotary Guided.**
   `OpParams::RotaryFlow::pass_lead` takes `RotaryLead { None, Tangential
   { radius } }`, `None` by default, and the operation hands it to the
   kernel (`RotaryFlowParams::pass_lead`). The project file reuses
   #7506's `RotaryLeadDto`: the key `pass_lead`, `{"tangential":
   {"radius": r}}`, written only when a lead is on (absent = off, no
   version step), so every older project loads and resaves byte for byte.
   The edit stamp adds bytes (`rotary-flow-tangential-lead`, the radius)
   only when a lead is on. The doors are Guided's: `RotaryLead::validate`
   at the kernel, in the sane door and in `stored_refusal` (finite and
   above 0, refused by name: "Rotary Flow: the tangential lead radius
   ..."). MCP `add_operation` / `edit_operation` take the key through the
   generic params patch; `null` turns the lead off. The page reuses
   Guided's `pass_lead_editor` on the Lead in / Lead out tab (armed by its
   checkbox, 2 mm seed).
2. **Rotary Flow reads the real tool's column.** Before this part,
   `prove_path` and the lead's own proof read only the swept ball. A
   radial plunge rides its own column, which those reads cover; a lead
   stands beside it, so a face that overhangs the lead (a flange, a lug,
   a plate over the ground beyond the band's end) could reach the shank
   or the holder with no read seeing it. #7506 reads the column for
   Guided with the real tool body (`rotary_lead::Body::of`: the ball up
   the flutes, then `shank_d / 2`, then `holder_d / 2` above the shank
   length). Flow now takes the same read: `ld.with_column(Body::of(p.tool))`
   in `rotary_flow`. The call stands below `prev_dir` and away from the
   `Leads::new` line, which #7385 and #7510 both edit. This is a safety
   gain only. It can only refuse a lead, and a refused lead keeps
   today's plunge or lift with a note naming the pass and the band part
   ("Rotary Flow: pass 1 of band 1 keeps its plunge - the tangential
   lead-in is not written: the shank above it comes ... inside its 3.000
   mm radius - a face overhangs the lead").
   The column now runs along the pose until it stands on the hop
   cylinder, then on by the ball radius (`rotary_lead::to_hop`). #7506's
   run was the radial length `hop - rho + r` along the pose. That reaches
   the cylinder only on a radial pose: a pose leaned by alpha climbs only
   about `cos alpha` of it, so past a lean of about 34 degrees the column
   stopped under the top of a tall face. Guided cannot lean, so this
   corrects #7506's column for the leaned poses that Flow brings. On a
   radial pose the run is the old length, bit for bit.
3. **Where Flow takes a lead** is unchanged from #6770. A lead is
   written wherever a Lift hop joins a pass: the opening, each Lift link
   in a band, the clearance hop between bands, a Spiral or Spiral-lap
   seam that falls back to the hop, and the exit. A spiral that stays in
   the cut (the full-band spiral, a seam ramp) never calls the driver.
   A full spiral band therefore takes one lead-in and one lead-out.
4. **The rules that came after #6770 hold.** The lead holds the pose the
   emitter states at the join (`cut_pose`): the lead/lag XOR lateral
   shift rule of #7362 decides that pose before the lead sees it, so a
   leaned or shifted pass gets a lead that keeps its lean or shift.
   #7385 (the leaned pose in the air) changes where the emitter aims the
   plunge and the retract's top pose. The driver calls the emitter's own
   `open` / `link` / `retract` / `exit` when a lead is refused, so the
   fallback is whatever those calls write on that branch. The
   closing-edge chains (#7381 / #7397) change the passes, not the joins.
   The lead reads the pass it is given.
5. **Joins with open PRs, for whichever merges second.**
   - #7385 (the leaned pose in the air): #7385 turns the tool to the
     leaned pose by a rapid on the cylinder before the plunge. With a
     lead written, `Leads::link` / `open` call `index` / `open_above`,
     then `emit.lead`. The turn from the air pose to the lead's pose then
     happens inside the lead's plunge, from the cylinder to the top of
     the lead circle. That move is 2 x radius off the skin and is proved
     by `prove` (with its axis drift), so it is safe, but it is not #7385's
     rule. Resolution for the second to merge: post #7385's in-air rapid
     turn to the lead's pose before the lead's plunge, and pin it.
     #7385's unused `aim.first` is harmless (the next open or link
     overwrites it).
   - #7477 / #7510 (stock to leave, the stepdown ladder): the levels plan
     with `grown(p.tool, s)`, which grows the diameter only, so
     `Body::of(grown)` reads the shank and the holder against the bare
     model, not the model plus the stock to leave `s`. Resolution for the
     second to merge: build the column from the real tool and add `s` to
     each band. Each level's leads read the model, not the level floor:
     where a join climbs at an angle beta, a lead dips up to
     `radius x (1 - cos beta)` below the join radius. In a roughing level
     that is a feed move into stock under the floor, not a gouge. Say so
     in #7510's decision file.
6. **Off is bit for bit.** Lead off reaches the kernel as
   `RotaryLead::None`. The driver then makes the same emitter call, with
   no note and no stamp or file bytes. The Rotary Flow goldens, the
   motion `seams` Lift digest and the example catalog do not change.

**Why**

The user asked for the lead to be reachable on Rotary Flow (#6762). The
kernel has carried the lead since #6770. Guided's plumbing is the shape
reviewers have already read, so Flow takes it unchanged. The column
read was proposed for this part in #7506.

**Dropped**

- A Flow-only lead hint text. The editor and its hint are Guided's. The
  hint says "each pass a lift joins", which is true on Flow too.
- A lead on a spiral that stays in the cut. It never lifts, so there is
  no plunge to replace.
- Refusing the program when a lead fails. The issue asks for the
  fallback with a note.

**Cost of a change later**

Another lead kind is one `RotaryLead` arm and one `RotaryLeadDto` tag,
shared by both kinds. Dropping the column read for Flow is one line.

**Pins**

- `camcraft-motion` `rotary_flow::lead`: a plate over the lead that
  only the tool's column meets (the column refuses, the ball read
  passes, the plunge stays), and a 6 mm shank over the 2 mm ball under
  a plate that the plain ball's lead clears (the shank is refused by
  name). The full
  spiral band takes one lead-in and one lead-out. #6770's five are kept:
  tangency and held pose, the hop fit, the ball gouge, the door, and off
  having no note.
- `rotary_flow::lead_pose` and `operations::rotary_flow_lead::a_leaned_or_shifted_pass_takes_leads_that_keep_the_join_pose`:
  under a 15 degree lean and under a 1 mm shift, every lead is written,
  and each lead-in's chords keep the join's tool axis (the tool turns at
  the join no more than the part turns to the next station).
- `rotary_lead::tests::the_column_on_a_leaned_pose_reaches_the_hop_cylinder`:
  a face 5.3 mm up a 60 degree lean, past the radial run but under the
  hop, is refused; on a radial pose the run is unchanged.
- `operations::rotary_flow_lead`: on the laid bar's neck band, no plunge
  lands on the finished neck and no move leaves it along the radial.
  Every lead is written, verify holds nothing, and the stamp changes
  with the lead and with the radius. The lead-off stamp equals main's,
  as a literal.
- `project_roundtrip::rotary_flow_lead`: off writes no key and resaves
  byte for byte. The lead round-trips in Guided's key shape. A 0 radius
  is refused at the loader by name.
- `mcp::rotary_flow_lead`: add with the key, the key survives a later
  edit, a radius of 0 or below is refused by name, and `null` clears it.
- `rotary_flow_lead_page` (ui): the tab shows, the group arms with a 2 mm
  seed, Apply commits one undoable command, and undo turns it off.

Provenance: our own design on the #6770 lead law and the #7506 plumbing;
no vendor material consulted. Clean-Room Protocol.
