## #8079 - Rotary leads: a 90 degree Tangent arc and a straight Tangent line; the 180 degree lead is "Half circle"

**What was decided.**

- `RotaryLead` gains two shapes for Rotary Flow and Rotary Guided:
  `TangentArc { radius }` (a 90 degree arc) and `TangentLine { length }`
  (one straight move). Both lie in the plane of the pass tangent and the
  station radial at the join, as the half circle does, and the tool holds
  one pose through the lead.
- **Tangent arc**: the arc's centre stands `radius` off the join on the
  side of the tool axis (where the half circle's centre stands). The
  lead-in starts `radius` off the pass and `radius` back along it, moving
  in toward the pass, and meets the pass tangentially; the lead-out is its
  mirror (it leaves along the pass and turns out).
- **Tangent line**: the lead-in runs from `length` back along the pass
  tangent onto the pass start; the lead-out from the pass end to `length`
  on past it.
- **Where the plunge stands.** The half circle starts straight over the
  pass start, so its plunge is the radial plunge. The new shapes do not,
  so the tool first moves across ON the plunge cylinder (rapids chorded as
  the index chords that cylinder, under the join's pose) to the point of
  that cylinder that stands over the lead's start along the join's radial,
  and comes down along that radial. A lead-out that ends off the pass end
  rises along the join's radial onto the retract's cylinder and moves back
  across on it (feeds), and the retract's own move ends over the pass end.
  So every point of a lead, the air points included, stands at or under
  the cylinder the tool came down from: the hop for a link (issue rule 2),
  the clearance for the program's opening, where main's own opening
  stands. On an axial pass the move across is one move along the axis;
  on a pass that turns about the axis it follows the cylinder.
  Rejected: a slanted plunge from over the pass start to the lead start
  (it is not what a machinist means, and on a long line it runs a feed
  diagonally down near the part); landing the index over the lead start
  (it turns the rotary to that station, and the lead must hold the join's
  pose); one straight move across from over the join (the pre-review
  found its far end 3.19 mm over the hop for a 10 mm line on a ring:
  `hypot(hop, length)`).
- **Axial reach.** No point of a tangent arc or tangent line - its
  moves, its plunge and rise, its moves across - may stand past the
  part's axial ends: the model's own ends, clipped by a stated axial
  window. Past an end there is nothing the proofs read: the stock held
  past it and the chuck are not in the model, and a line has no other
  bound along the pass (a 60 mm line on Rotary Guided fed 60 mm along the
  axis through a held bar). Such a lead is not written: the pass keeps
  its plunge or lift, and the note names the pass, the end (the model's
  end, a held end where the stated stock goes on past it, or the window's
  end) and the reach (`rotary_lead_reach.rs`). **The user's ruling on
  #8652 (2026-12-24): on Rotary Guided tangent leads extend past the
  part's free ends, the way the half circle already reaches past a free
  end; they stay out of the chuck and fixture side.** So a free end - the
  model's own end with no stock stated past it - lets a lead reach past it as far as the
  half circle that fits at its join does: half the room between the join
  and the hop (`0.5 * (hop - R_join)`; 4.995 mm for the 4 mm ball on the
  R 10 bar under a R 22 hop). `R_join` is the join's radius as `cyl_of`
  reads it: with a lateral shift, the height along the shifted radial, a
  hair under the true distance `hypot(R_join, shift)`, so read against
  the true distance the reach can run up to about 0.005 mm further (a 1 mm
  shift, ball 4, hop 18). A held end (the stated stock goes on past it,
  toward the chuck) and a stated window's end stay strict.
  The floor, the swept-ball proof, the tool column, the keep-out
  and the hop fit read the lead past the end as everywhere else. Chosen
  over an unbounded reach because past a free end nothing is modelled
  either, and the half circle's reach is the one main already writes
  there; chosen over the strict end because the user ruled it. A model
  with no stock stated cannot tell its chuck end from its free end: that
  end is read as free, as main's half circle reads it; stating the stock
  (or a window) keeps it strict. On Rotary Flow a ring pass turns about the axis at
  one station, so its leads cannot reach an end; a helical pass (a
  groove) also runs along the axis, so its leads at the first and last
  turns can, and they are bounded the same way (a 1 mm tangent arc off
  the groove's pass 1 is refused, 0.164 mm past the model's end). Under
  a lean the ball centre is not the whole tool: the tilted body stands
  along the axis past its centre by more than its radius, so a lead whose
  centres keep within an end can still carry the body past it (round 4:
  leaned 10 degrees on 5 axes, the groove's 6 and 10 mm lines reached
  0.149 / 0.179 mm farther past the low end than lead-off's body). So
  leaning, a tangent arc or line's body - the ball and each band's rim at
  the lead's pose - may stand past a strict end no farther than the body
  of the same program with the lead off does (read once from that
  program, `rotary_lead_drive::flow_lead_off`); a lead that would is not
  written, by name (`Reach::body_holds`). Rejected: lead-off's body at
  the join alone as the bound (it stood down every 1 mm line on the
  leaned groove though the program's own body reaches farther, with no steel near); a body
  read with no lean (the body stands about the centre as on the pass).
  Planning that program doubles the time of a leaned tangent lead (the
  groove: 0.22 to 0.44 s, release build); a stepdown level is planned with
  its own pattern memo.
  The half circle is not read by this reach: its own is bounded by the
  hop fit, and its program stays main's, bit for bit.
- **Workholding: every tangent lead is judged by the post gate's own
  law** (round 7; Rotary Flow and Rotary Guided, lead-in and lead-out, arc
  and line). Once a lead is planned, the kernel writes its moves on a trial
  program that starts where the tool stands, in the pose it holds
  (`Emitter::trial`): a lead-in from the plunge cylinder through the
  pass's first chord, a lead-out through the retract or the exit that
  follows it. Those are the moves the program would post, by the same
  emitter, with the stock to leave laid down (`lay_down`), so the pass's
  lean, its lateral shift and the turn about the axis are in them. The app
  hands them (`operation::rotary_lead_gate`, `multiaxis::LeadSteel`) to
  `fixture_struck::path_hits`, the check the post gate runs: the setup's
  boxes, turning and fixed, the machine table with them, each in the frame
  the gate reads it in; the whole band stack (flute, shank, holder, the
  spindle housing the machine states); the closed meshes that acquit a box;
  the C words where the spindle turns the part.
  **What falls back.** Any strike, and the lead is not written: the pass
  keeps lead-off's plunge or lift at that join, bit for bit, the note names
  the pass and the part of the tool that would strike, and one more note
  counts the leads held. So does a lead the spindle's C cannot hold (on a
  mill-turn, along a helical pass, the lead's tips leave the tool's
  radial): the C stamp would refuse the whole op, so that is read with no
  workholding too. So does every tangent lead beside fixed steel on a
  machine that stacks two rotaries under the work (an A-C trunnion),
  where the gate judges fixed steel along the track of the whole program
  (#1973), which one lead does not hold.
  **Why it gives the wanted law.** Every other move of the program is
  lead-off's, and a lead-out's retract and exit end over the pass end as
  lead-off's do, so a tangent program has no more fixture problems than
  lead-off, and no fixture problem of a lead refuses an op lead-off posts.
  Rejected, all tried in rounds 3 to 6: windows past the part's ends (a
  chuck or a fixture within a computed reach held the end; past it no part
  of the stack might stand farther than at the lead's own join). They
  needed a bound for each thing the gate sweeps (the housing, the lead's
  size, the upright frame of fixed steel) and still read nothing inside the
  model's length (a chuck on a spigot that is part of the model, a clamp
  over the part) or beside the pass, so an op that lead-off posts was
  refused; and they held leads that no steel was near. Also rejected: the
  post gate as the only guard (a whole-op refusal where the lead-off
  fallback is at hand), and a comparison of whole programs with and
  without leads (it says that some lead strikes, not which).
  A chuck near a free end no longer closes that end by itself: a lead there
  is written where the gate's law finds it clear of the chuck.
  Not covered here: the op's stamp does not carry the workholding, as for
  every kind (the M2.3 law), so a clamp moved after the program was made is
  the live gate's to judge; the machine's travel limits are the gate's too
  (a lead may reach some mm past lead-off's moves); a pattern's copies are judged one by one at the
  post, as every kind's are. The gate also grows its boxes by the smoothing
  deviation a kind asks for (#5773); these two kinds ask for none, which a
  test pins.
- **No tangent arc or line dives under its join** (the round 2
  pre-review's blocker). Inside the part, a pass that starts or ends on
  the rounded edge of an air gap has a tangent that points in toward the
  axis, and a lead along it goes down: on a parted bar cut from one solid
  R 11.5 bar, a 6 mm line fed 6.47 mm into the stock, 3.39 mm deeper than
  main's deepest half circle there. Stock in a gap is not in the model,
  so no proof reads it. So no move of a tangent arc or line (the lead,
  its plunge or rise, its moves across) may come nearer the axis than
  its join's ball centre, past the float allowance; such a lead is not
  written, the pass keeps its plunge or lift, and the note names the pass
  and the depth (`rotary_lead_reach::floor`). Each straight move is read
  at its own nearest point, not only at its ends: on a groove cut with a
  lateral shift a 20 mm line whose ends both stood over the join passed
  2.8 mm under it in between. A lead along a radial ring, groove or bar
  face is level (a line stands at `hypot(R, s) >= R`, an arc's circle on
  the tool's side of the pass), so the floor does not fire there. It does
  fire where the pass is not level at its end: the groove's passes 2 and
  5, and a faceted ring cut with a lateral shift, where the lead runs
  along the flat's offset plane toward the flat's foot (a 12-flat ring
  with a 1 mm shift: 54 of 120 tangent leads, every lead-in of an arc of
  1 mm or more and of every line, by 0.001 to 0.097 mm). Those passes keep
  their plunge, the lead-off program there, and the note names the
  depth. It reads
  the tangent arc too: the arc rides the half circle's circle, but it is
  written at radii the half circle does not fit (it rises `r`, not `2r`),
  and on the shifted groove a 3 mm arc dipped deeper than any lead main
  writes there. Rejected: the floor on the line only (that loss), and a
  floor that reads the lead's points only (the shifted line above).
  Consequence: on Rotary Guided no tangent lead is written at an air gap
  (the pass meets the gap on its rounded edge); one is written where a
  pass starts or ends on a level face, as at a bar's free end (the ruling
  above).
- **Proof.** Every new shape runs through the same reads as the half
  circle, and the axial reach and the workholding law above: the hop-cylinder fit, the swept-ball proof
  (`rotary_lead::prove`, the `rotary_flow_guard::prove_path` law), the
  tool column (`Body::read`), and the "Do not touch" keep-out. The move
  across and the rise are in the proven chain and the keep-out list. A
  lead that is not proven is not written: the pass keeps its plunge or
  lift, and the note names the pass, the shape and the reason.
- **Stored names.** `tangential` keeps its meaning, the half circle (the
  UI's "Half circle"), so a saved job posts the same program. The new
  shapes are stored as `tangent_arc {radius}` and `tangent_line {length}`.
  The half circle's moves, notes and stamp bytes are unchanged, so no
  stamp salt is added (`stamp_8079.rs` is not needed: no generator output
  changes for an existing setting).
- **UI.** The Rotary Flow and Rotary Guided Lead in / Lead out tab is a
  "Lead in/out" drop-down: None, Tangent arc, Tangent line, Half circle,
  in that order (issue rule 3: the tangent arc is offered first after
  None). A shape picked after another keeps the size set.
- **Flat end mill and bull nose.** Both kinds already refuse any pass lead
  with a flat or bull-nose tool by name (the shaped seats); the new shapes
  are refused the same way, with no new code.
- **Rotary Parallel and Rotary Contour.** Their posed lead
  (`rotary_lead_posed`, #7479 slice A) plans the half circle only, so the
  new shapes are refused at their door by name ("pick Half circle"),
  until #7479 brings them there. Their UI is unchanged.

**Why.** The issue's reporter (a machinist) reads "tangential" as a tangent
arc or a tangent line, not a 180 degree loop that starts over the pass start
and runs backwards. The two shapes follow this codebase's own 2D leads
(`Lead::Arc`, a quarter arc; `Lead::Linear`, a straight line) set into the
rotary lead plane, from general machining practice.

**Dropped / not in this PR.**

- The 2D Contour lead labels (Linear -> Tangent line, Arc -> Tangent arc,
  Tangential -> Half circle, issue rule 6) are left for a separate change:
  they touch a different page, its tests and evidence, and this PR is
  already wide (motion, app, project file, UI). The follow-up is filed
  as #8812.
- Rotary Parallel, Rotary Contour and Rotary Offset get the new shapes with
  #7479.

**Cost to change later.** The shape geometry is one module
(`rotary_lead_shape.rs`); the stored names are additive enum tags, so a
later shape is one more tag.
