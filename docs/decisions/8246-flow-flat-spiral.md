## #8246 - Rotary Flow: spiral link styles and stepdown with a flat end mill or a bull nose

Builds on #8119 (Rotary Flow takes a flat end mill and a bull nose) and
#8055 (the spiral link styles under Rotary Flow's stepdown), both on
`main`.

**Decided (recommended option taken unattended).**

1. **The spiral link styles need no new geometry: the seat carries them.**
   The ball of the cutter's diameter plans the spiral as it plans a Lift
   program (the lap-and-ramp, or on a full band the one continuous curve),
   and #8119's seat (`rotary_parallel_shaped::Seat`) seats every point it
   states and proves every move, exactly as for the Lift passes: each
   point moves out along its pose until the real cutter rests on the
   part, each cut between seated points is proved to the seat's depth,
   split, cut as a step or refused by name, and each rapid is proved
   clear. The seat reads any posed chord program; nothing in it is
   specific to the Lift link. A cut pose that is not Flow's own law is
   refused by name (`Seat::end`), and an arc is refused by name ("move N
   is an arc"): the spiral's helix arcs are fitted only where the pose
   holds (`rotary_flow_helix`: a posed wind emits chords), so a Flow
   spiral states chords only, which the pins check. The refusal "a spiral
   link style (its ramps and helix arcs are planned for a ball)" is
   removed (`rotary_flow_shaped::refuse`).

2. **The stepdown seats each of the ball's levels, and holds each level
   over its floor by the same proof** (`rotary_flow_shaped_ladder`). The
   ball plans the ladder as for a ball tool (`rotary_flow_levels_after`,
   the earlier operations of #7511 included), then:
   - a level held outside a floor `f` is seated against the part AND a
     prism about the axis whose faces touch the cylinder of radius `f`
     from outside (`floor_prism`: the n-gon whose inscribed circle has
     radius `f`, `n = ceil(pi sqrt(f / SAG))`, at least 64 sides, its
     corners at most `SAG` = 0.001 mm out). The floor cylinder lies wholly
     inside the prism, so the seat's proof that no move carries the cutter
     deeper into that mesh than its proved depth (0.002 mm at most for the
     cutter read a tenth of a micron narrower, the seat's graze, so about
     0.0021 mm for the real one) is the proof that the level never cuts
     under its floor by more than that:
     never as deep as the level after it, one stepdown lower. The ladder
     plans such a level on the station radials (pinned by #7380's
     `flat_stepdown.rs`), so it is seated under the radial;
   - the last level (no floor) is seated against the part under Flow's own
     pose law, as the one-level program is;
   - the levels are joined by the ladder's own indexes on the hop cylinder
     (`rotary_ladder_run::join`), every rapid of the joined program is
     then proved clear of the part for the real cutter
     (`Seat::clear_rapids`, the same proof `Seat::path` gives a rapid), and
     the letters are walked on the joined program (#8119's pole split).
     The joins ride the hop cylinder, so they are clear by construction:
     the proof of the joined rapids is defence in depth that no public
     fixture can make fire. It is pinned through the ladder's own `finish`
     step (`a_join_rapid_through_the_part_is_refused_by_name`), with a
     rapid whose ends are clear and whose middle crosses the part.
   A floor that cannot be laid (not a positive radius, an empty span, or
   past about 6.8 m, where the prism would need more than 8192 sides) is
   refused by name.

3. **The spiral styles under a stepdown (#8055) are the same seat.** Each
   spiral level is a posed chord program, seated level by level as in 2.

4. **Every refusal that still applies stays, by name, with or without a
   spiral style or a stepdown**: a stock to leave, "Do not touch" items, a
   pass lead, a lead or lag angle, a lateral shift (`refuse`, now also run
   by the ladder entry). The app's refusal of the spiral styles on a
   limited C travel is unchanged. The app sends a stepdown to the ladder
   entry, so what reaches the one-level entry is Max passes with no
   stepdown; it is refused in those words ("Max passes caps a stepdown's
   levels, and no stepdown is set - set a stepdown, or clear Max
   passes"), not as a setting "not proved". The app's own check refuses
   that pair first when the operation is applied or opened; the kernel's
   words are the backstop. "Do not touch" stays refused by the kernel,
   but the app never passes it to Rotary Flow (#8119, unchanged here).

5. **The post stays held.** The rest the flat or bull-nose cutter leaves is
   still not measured: every program carries #8119's "cannot be posted"
   note, and the verifier's `RestUnjudged` holds the post. A program that a
   saved project brings back is held the same way
   (`tests/rotary_flow_flat_tool.rs`).

6. **Over a flat face the link cylinders stand higher by the rim**
   (`rotary_flow_shaped::rim_lift`). The flat-face law (#7380) poses the
   cutter off the station radial. A ball on a cylinder of radius `d`
   about the axis then still reaches `d - r`, but a flat bottom's rim
   reaches `d - r - (sqrt 2 - 1)(r - c)` (`r` the radius, `c` the
   corner; the bound holds for every pose square to the axis). With a
   clearance that the ball clears the blank by, the opening rapid put a
   3 mm end mill 0.61 mm into a 15 mm blank (1.5 mm shank, Lift and both
   spirals). So where the part has a flat, the one-level program's
   clearance and retract cylinders, and under a stepdown the hop over
   the stock, stand `(sqrt 2 - 1)(r - c)` higher, and a note says so. No job is refused
   for it. A ball, and a part with no flat, are unchanged. This also
   changes the one-level Lift program of #8119, which had the same
   rapid on `main`.

7. **A foil at the rim may be deeper than one stepdown.** A level held
   outside a floor poses on the station radial, and the last level on the
   flat-face law, 28 to 66 degrees off it over a flat. The two rims do not
   sweep quite the same stock at the ends of the band. Of 1,028 random
   jobs with a stepdown, 27 (26 of the 500 with a 6 mm tool) cut up to 0.98 mm
   more than the stepdown there, in a foil less than 0.05 mm wide at the
   outermost rim. Further in, no job is over. The air skip has no part in
   it: with every skip off, the 8 jobs tried give the same numbers. The
   ball of the same diameter is never over in these jobs.
   The program says it in a note, only where it can happen: a stepdown
   of several levels over a flat face. The path is not changed: to pose
   every level as the last one is a larger change, with a new proof of
   each level. **The hold at the post (`RestUnjudged`) for a flat or a
   bull nose does not go away before somebody has judged this foil
   again.**

**Evidence.**

- Before (the #8119 base): both spiral styles, with a flat end mill and a
  bull nose, refused "Rotary Flow with a flat end mill: a spiral link
  style ... - use the Lift link style"; a stepdown refused "... a stepdown
  ... leave the stepdown empty".
- `tests/rotary_flow/flat_spiral.rs`: on the oval bar of #7523 slice 2,
  each spiral style with each cutter generates, states chords only, and
  keeps the cutter down between passes (no retract inside the band; Lift
  retracts at every pass); the suite's own oracle (none of the kernel's
  code) reads every program within the proved depth with no rapid in the
  part (heavy lane).
- `tests/rotary_flow/flat_stepdown_tool.rs`: on the same bar in a round
  blank of R 9, stepdown 1 mm, with Lift and each spiral style and each
  cutter: at least four levels, each floor deeper than the one above, the
  last level the finishing plan; the tip read along every cutting move of
  a floor level never stands under its floor by more than the proved
  depth, while the ball's own levels take it 0.0084 mm under one; the
  joined ladder generates and a spiral ladder retracts less than a Lift
  ladder; the oracle reads the joined program within the proof against
  the part, and each level against an inscribed 4096-gon of its floor
  (heavy lane).
- What cannot be proved is still refused by name: the oval bar turned
  about Y, where every turn wraps `B` through 180 degrees, is refused
  "Rotary Flow: move N ... B wraps through 180 degrees" for each spiral
  style, alone and under a stepdown (`flat_spiral.rs`).
- `rotary_flow_shaped_ladder_tests.rs`: the prism holds its cylinder
  inside and stands at most `SAG` out, about a tilted axis; a flat end mill
  and a bull nose under the floor are lifted onto it, never more than
  `SAG` over it; a floor that cannot be laid is refused by name.
- `tests/rotary_flow/flat_rim.rs`: on the stadium bar in a round blank
  of R 15, no rapid of a flat or bull-nose program (each link style, no
  stepdown and a stepdown) brings the cutter's bottom into the blank.
- Through the app (`tests/rotary_flow_flat_tool.rs`): both spiral styles,
  and a stepdown with Lift and with Spiral, on the turned bar with a flat
  end mill and a bull nose, are judged by the verifier on the real cutter
  with no gouge, and the post is held by the rest only; the remaining
  refusals hold with a spiral style and a stepdown set.

**Dropped.**

- Checking the floor analytically (the cutter's nearest approach to the
  axis along each move): a second proof beside the seat's. The prism
  reuses the seat's proof unchanged; it costs at most 0.001 mm of stock on
  a roughing level.
- Seating the joined ladder as one program: a floor level poses on the
  radial and the last level on the flat-face law, and one seat holds one
  law, so it would refuse one or the other by name.
- Measuring the rest so that the program can post: #8119's follow-up,
  unchanged.

**Cost to change later.** A new link style or level law of the ball is
carried as long as it states posed chords under the law its seat is
given; one that states arcs, or a pose off that law, is refused by name
until its seat is taught. The floor prism is local to
`rotary_flow_shaped_ladder.rs`.
