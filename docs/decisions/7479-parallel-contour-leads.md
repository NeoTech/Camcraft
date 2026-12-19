## #7479 (slice A) - Rotary Parallel and Rotary Contour: a tangential lead-in and lead-out

Slice A of #7479 covers Rotary Parallel and Rotary Contour. Slice B, the
Rotary Offset ramp and helix level entry, is a separate writer and a
separate PR.

**What was decided**

- **One option, named like the 2D lead kinds.** Both kinds take
  `pass_lead: RotaryLead`, the enum of the shared lead module
  (`rotary_lead`, #6770): `None` (the default) or `Tangential { radius }`.
  The page shows it on a new **Lead in / Lead out** tab as `Lead in/out`
  = None or Tangential, with a `Lead arc radius` row. These are the 2D
  Contour's own kind name and radius row. The other 2D kinds (Linear,
  Arc, Perpendicular) are not offered. A straight lead on a turned bar
  would leave the arc's plane, and the issue asks for Tangential only.
- **The lead law is #6770's.** It is a half circle of `radius`, tangent
  to the pass at the join, in the plane of the pass tangent and the
  station radial (`rotary_lead::half_circle`). The tool stands
  `2 * radius` off the pass where the lead begins. The lead-out mirrors
  the lead-in at the pass end.
  - The pose is held through the lead: the first cut move's pose on a
    lead-in, the last cut move's pose on a lead-out. So the rotary axis
    does not turn during a lead.
- **Where a lead applies.** A lead-in replaces a radial plunge onto a
  pass start, at the opening and at every index-and-plunge. A lead-out
  goes in front of a radial retract or a radial exit off a pass end. A
  ramped infeed (#15) is not a plunge, so it takes no lead.
  - A plunge or a lift that does not run along the station radial takes
    no lead: the axial links of a standing bar without radial heights.
    The summary note counts what was written.
- **The proof.**
  - Every lead is read by the swept-ball law of `prove_path`
    (`rotary_lead::prove`): the ball radius less the oracle's float
    allowance, plus the drift of the pose between the two ends of each
    chord. The chain it reads is the exact one that is posted: the
    cylinder point the tool came from and the lead, or the lead and the
    retract or exit point it rises to.
  - The pass's own chords are not part of the lead's proof: the ladder
    owns them, within its tolerance. The one lead chord that ends on the
    pass may come as near the part as the pass station itself stands
    (read by the same clearance oracle), and never nearer. Every other
    lead chord keeps the full law.
  - The lead is tangent to the pass's slope at the join, read through
    three stations by chord length (the slope of the quadratic through
    them). On a straight pass that is the chord. On a ring it is the
    circle's tangent. A first try read the pass's first chord in the
    proof and was tangent to the ring's secant, which runs backwards
    inside the ring: every lead-in on a laid bar's rings was refused at
    0.998 mm against a 1 mm ball. With the proof reading the lead only,
    those leads are proven either way; the slope through three stations
    keeps the circle off the ring's inside rather than leaning on the
    join's allowance. A slope more than 45 degrees off the chord does not
    read as the pass's own, and the chord stands in for it. Pinned by
    `the_slope_of_a_ring_is_its_tangent_and_of_a_line_its_chord`.
  - **The tool column, read with the real tool.** At each lead point,
    under the held pose:
    - the ball radius holds from the centre out to the cylinder the tool
      links on;
    - each shank band holds its own radius over its own span above the
      tip, read from the job's own stack-law cutter (`Cutter::shank_bands`:
      the stated shank from `flute_len` up, or a necked tool's drawn
      bands);
    - each holder band holds its own radius (`Cutter::holder_bands`: the
      holder cylinder where it reaches, or a modelled body's bands).

    This is the column law of the Rotary Guided leads (#7506,
    `rotary_lead::column`). The #7506 pre-review found that the column
    read at the ball radius is too small: the catalog's BN-0300 is a
    3 mm ball on a 4 mm shank. So this hook reads the real tool, the same
    cutter that the radial field law (`rotary_into`) judges the final
    path with. A radial plunge rides its own column, which the swept ball
    reads. A lead stands beside it, where a face that overhangs the lead
    meets the shank or the holder, not the ball.
    - Without the column, the pre-review's roof fixture wrote a lead
      that the radial field law later convicted (`ShankHit`, which holds
      the post). The op was clean with plunges and became unpostable
      with leads on.
    - At the join, the column may come as near as the join itself does,
      as for the swept ball.
    - The law sits in this hook's own file, because #7506 adds
      `rotary_lead::column` and is not on `main` yet. Its signature takes
      a `Basis` that this hook does not have, so the name is kept
      (`column`, a `Plan` method here) and the signature is not. Once
      both merge, the two can share one function that reads the cutter
      (named follow-up).
    - Pinned by:
      - `a_lead_under_an_overhang_keeps_its_plunge_with_a_note`: the
        roof edge is 1.2 mm off the column, between the 1 mm ball and the
        1.5 mm shank;
      - `the_overhang_is_read_with_the_shank_radius_not_the_ball`: the
        same roof with a ball-wide shank writes the lead;
      - `a_holder_under_an_overhang_keeps_its_plunge_with_a_note`.
  - **The non-centre-cutting tool.** The hook runs after the
    centre-cutting guard (`plunge_solid::guard_posed`), so the guard does
    not read the descending half of the lead-in arc. A lead-in descends
    at most as steeply as the radial plunge it replaces, and over a
    shorter depth, so it asks no more of the tool's centre than the
    plunge did. The rotary twins cut with a ball nose, which cuts at the
    centre.
  - The model is the operation's part.
  - Every lead point must stand at or under the cylinder that the tool
    came from, or rises to (the retract cylinder, or the clearance one at
    the opening and the exit). That keeps the lead inside the clearance
    radius.
- **Not proven, not written.** A lead that is not proven is not written:
  the pass keeps its plunge or its lift, and a note names the kind, the
  pass and the reason, in the form of the Flow driver's notes. One
  summary note gives the radius and the count of lead-ins and lead-outs
  written. With the lead off there are no notes.
- **One hook on the posed world path** (`rotary_lead_posed`). It is
  applied in the rotary twins' arm of `generate.rs`, after the
  centre-cutting guard and before the spindle-C stamp. It reads each
  move's stored pose and recovers the ball centres by the pivot law
  (`centre = tip + r * pose`). It touches no pass planner: `rotary.rs`,
  `rotary_links.rs`, `radial.rs` and `rotary/flat.rs` are unchanged.
  The same hook serves the laid Parallel raster, the laid Contour rings
  and the standing Contour with radial heights.
- **Off is the program bit for bit.** With `RotaryLead::None` the hook
  returns the path it was given, untouched. The project key is written
  only when the lead is set: an absent key is off, and an old file
  resaves byte-identical. There is no version step (the serde-default
  law). The operation stamp adds bytes only when the lead is on, so
  every existing op keeps its hash. The goldens and
  `examples/catalog/multiaxis/wrapped` do not change.
- **The door.** A radius that is not finite or not above 0 is refused by
  name (`RotaryLead::validate`).
- **MCP.** `add_operation` and `edit_operation` read `ParamsDto`, so the
  key `pass_lead` (`{"tangential": {"radius": 2.0}}`) rides both with
  no MCP-specific code. Off has no spelling of its own: it is the absent
  key, and a patch clears it with `null`, the patch door's own way to
  remove a key. A `"none"` value was tried and dropped: the patch door
  refuses a key that does not come back on save, and off is never
  written. `list_operation_types` traces it from
  serde.

**Why**

- A hook on the posed path keeps this diff away from the pass planners.
  #7328 (the `rotary_parallel_wrap` kernel), the Contour non-round work
  stacked on it, and #7477 (stock to leave) all change those planners or
  their call lines. The world path also carries the exact pose of every
  move, so the held pose and the proof read what the post will write.
  Relink-level planning would have to compute the pose in the laid frame
  and carry it through `posed`.
- The posed path's links are radial by construction (M13.8,
  `rotary_links`, `radial_relink_z`). So "a plunge along the station
  radial" and "a feed retract along it, then a rapid" identify the
  link moves without a flag from the planner.

**The lead and the stock to leave (added at the merge of #7477)**

- **A lead keeps the stock to leave.** #7477 gave Rotary Parallel a
  radial stock to leave `s`: the pass is planned and guarded with the
  ball grown to `r + s`, and its note says that the guards prove each
  move against the part grown by `s`. The hook runs after that, so it
  takes `s` and reads the ball of each lead grown the same way: the
  swept-ball proof and the ball's part of the column read `r + s`. The
  rule at the join is unchanged. A lead that would pass inside the
  allowance is not written; the pass keeps its plunge or lift, and the
  note names the allowance. Only a refusal that the grown ball made
  names it: a lead that does not fit, or that the shank or holder
  refuses, is refused as at `s = 0`. Without this, a lead of a radius up to `s`
  beside a shoulder was written with its ball up to `s` inside the
  allowance (measured on a stepped shaft: 1.5 mm off the part where
  the pass stands 2 mm off it).
- **The shank and the holder keep their real radii.** This follows what
  #7477 does for the pass: it grows the ball only, and the stack laws
  judge the shank and the holder at their own size. The allowance is a
  promise about the cut surface, which only the ball makes.
- **The moves do not change.** The lead's centres are the real ball's
  (the stream already states the real tip), so `s` changes only which
  leads are written. With `s = 0` the hook reads as before, bit for bit.
- **Rotary Contour has no stock to leave**, so it passes 0.
- Dropped: refusing every lead when `s > 0`. It is simpler, but it takes
  the lead away exactly on semi-finishing passes, where most leads are
  clear of the allowance.

**Considered and dropped**

- **A `RotaryLead` argument through the relinks (`radial_relink`,
  `radial_relink_z`, `flat::plan`) and a held-pose range through
  `posed`.** Dropped: it changes the kernels the three in-flight PRs
  change. `rotary.rs` is already over 400 lines. And the laid Contour
  would need its lay/unlay frame threaded through the pose law.
- **The 2D `Lead` enum and `LeadDto` as the stored type.** Dropped: it
  would accept Linear, Arc and Perpendicular, which the rotary law does
  not plan. A dedicated `RotaryLeadDto` refuses them at parse, by serde's
  "unknown variant" error.
- **A lead on the axial links of a standing bar without radial
  heights.** Dropped: those links are not radial. The issue asks for a
  lead in the plane of the pass tangent and the station radial, joining
  a radial plunge or lift.

**Follow-ups (named)**

- **#7328's wrap kernel (`rotary_parallel_wrap`).** The hook runs on the
  path the twins' arm produces, and #7328 sends its wrap passes through
  the same arm and the same `guard_posed`. Once both are on `main`, a
  wrap path's radial plunges and retracts take the lead under the same
  proof. The follow-up is a pin on a non-round part with the lead on (no
  radial plunge where it fits, a note where it does not). This PR does
  not stack on #7328.
- **Rotary Contour on non-round parts (#7175 slice 2).** The same reading
  applies, and it needs the same pin when that work lands.
- **Slice B (Rotary Offset ramp or helix entry).** Separate writer.
- **One column law.** Once #7506 is on `main`, the hook's `Plan::column`
  and `rotary_lead::column` can be one function that reads the real
  cutter's shank and holder bands.

**Cost to change later**

- The hook is one function and one call. Moving the lead into the
  relinks later would replace that call, and keep the file key, the
  stamp, the page and the notes.
