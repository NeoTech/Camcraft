## #4584 - Corner loops and contour overcut for plasma, waterjet and laser

**What was decided**

- One kernel module, `crates/motion/src/sheet/corner.rs`, lays the corner
  loops and the overcut. Plasma, waterjet and laser use it. The three
  parameter sets carry one new field, `finish: ContourFinish`
  (`corner_loops: Option<CornerLoops>`, `overcut: f64`).
- A corner loop is laid at an outside corner of the part: a corner where
  the cut turns away from the scrap. This includes the corners of a hole
  that point into the hole. An inside corner never takes a loop.
- `min_angle` is the turn of the cut direction at the corner, in degrees.
  A corner that turns by `min_angle` or more takes a loop. A corner that
  turns by more than 170 degrees takes none and the path notes say so.
- `size` is the distance that the cut runs straight on past the corner,
  measured from the point where the two offset edges meet. The triangle
  loop then goes straight across the scrap and straight back. The arc
  loop turns on the one circle that touches both offset edges `size` mm
  from that point. The arc is sent as two arcs, each less than 180
  degrees.
- A loop is checked against the same forbidden region as a lead: the part
  and its neighbour parts, grown by the kerf radius. A loop with no room
  is halved, at most four times in total, with a note. If no try fits,
  the operation is refused by name. The kerf law then judges the laid
  moves again, as before.
- The plasma operation keeps `overburn` for small holes. The new `overcut`
  applies to each closed contour that the small-hole rule does not cut.
  Waterjet and laser had no overcut; they get `overcut` for each closed
  contour without tabs.
- With a plasma exit pick, the pick sets the end of the cut. The pick must
  be at or past the overcut, the same law as the overburn of a small hole.
- Corner loops and overcut are refused with control compensation
  (G41/G42), at the command door and in the generator.
- A tabbed contour, a waterjet tight hole and a plasma small hole take no
  loop and no overcut. The path notes say so for the first two.
- The project file and MCP get two additive keys on each of the three
  kinds: `corner_loops` (absent = none) and `overcut` (absent = 0). The
  stamp writes nothing for a plain finish, so no stored stamp moves.
- The plasma post gate reads the ring of a cut as its whole lap
  (`sim::verify::plasma::geom::ring_of`). A loop stays part of the ring.

**Why**

- One module gives the three cuts the same geometry and the same
  refusals. The laser already rides the waterjet generator.
- A separate `overcut` keeps each stored plasma project and each golden
  as it is. If `overburn` applied to all contours, each project with an
  overburn would cut differently after an update.
- Under G41/G42 the control offsets the programmed part contour. A loop
  on the offset path has no programmed twin, so the two paths would
  disagree. A refusal is safer than a guess.
- The old `ring_of` returned the first stretch that comes back to a point.
  With a loop, that stretch is the loop's triangle. The gate then judged
  nesting and crossings on a triangle in the scrap, and a loop through an
  earlier part passed with a warning only. The pin
  `a_corner_loop_through_an_earlier_part_is_a_cut_crossing` shows this.
  With the loops kept in the ring, the cut-crossing law refuses such a
  loop independently of the generator.

**Considered and dropped**

- Loops on a tabbed contour: each stretch ends beside a tab, and a loop
  near a tab can cut the bridge. It needs its own law.
- Loops under G41/G42 with a programmed twin: more post work than this
  issue asks for.
- Stripping the loops from the gate's ring: the crossing law would then
  not see a loop that runs through an earlier cut.
- Skipping a loop that has no room, with a note only: the issue asks for
  a refusal by name.
- Fields on the three operation pages: filed as a follow-up issue. The
  parameters are reachable through `EditOperationParams`, the project
  file and MCP.

**Cost to change later**

- `size` and `min_angle` are stored in project files. A change of their
  meaning needs a file migration.
- `ContourFinish` is a motion type that the three app operation types
  hold directly. A field added to it reaches each of them in one place.


## PR #5068 review fix: loop reach

- Chosen: report the maximum distance of the laid loops from the offset-edge
  intersection. The arc's farthest point is an explicit move endpoint.
  The maximum uses only accepted loops after shortening and overlap skips.
- Why: the straight run `size` does not bound an arc's reach. A 5 mm run
  at a 90 degree turn reaches 12.071 mm from that intersection.
- Dropped: limit the arc radius to make `size` bound its reach. That changes
  the stored parameter's meaning and the generated cut.

## PR #5068 rework: merge of main (#4583, #4585, #4586)

- Chosen: the plasma overcut, the corner loops and the refusal of an exit
  inside the overcut move from `plan_closed` into the seat of main
  (`plasma::seat::Seat::at`). So each start of main (a pick, a corner
  start, an edge start, the automatic start) takes them the same way.
- Chosen: a corner start steps to the next corner only when a lead finds
  no room. A law of the finish (an overcut longer than the lap, a loop
  with no room or no finite geometry, an exit inside the overcut) is
  refused by name at the first corner seat with room for its leads.
- Why: a step round a law would change the start with a note that names
  the wrong cause (no room for the leads).
- Dropped: try each corner and fall back to the automatic start on any
  refusal. The cut would be safe, but the note would be wrong.
- Chosen: a tabbed plasma contour takes no corner loops and no overcut,
  with a note, as the tabbed waterjet contour already does.
- Chosen: the corner rule of the path rules reads the corner loops of a
  ride (`sheet::corner::Detour`). At a looped corner, the rule holds from
  `before` mm ahead of the loop to `after` mm past it, the loop included.
  The pass of the overcut over a corner is placed on the plain ring, less
  the extra length of each loop before it. A ride with no loop keeps the
  rule of main unchanged.
- Why: with loops the ride of one lap is longer than the lap of the ring,
  so the copy at `s + lap` falls in the wrong place.
- Dropped: one rule interval for each of the two passes of a loop (on and
  off) only. The middle of a long loop would then cut at full feed with the
  THC free next to the corner. The slower choice is the safe one.
- Dropped: refuse the corner rule together with corner loops. The two work
  together.
- Chosen: when a corner start of main puts the start on an outside corner,
  that corner takes no loop. The generator cuts it plain (the kerf round)
  and writes a note that names the corner. The other corners take their
  loops, and the overcut runs as usual. Pinned by
  `plasma::finish_tests::a_corner_start_takes_its_corner_plain_and_loops_the_other_corners_then_the_overcut`.
- Why: the lead-in arrives at that corner, so the ring has no join there
  to replace with a loop. A plain corner is the cut of main without this
  feature: it is safe, only less sharp. A note tells the user why.
- Dropped: refuse the corner start when the corner takes loops. The cut is
  safe, so a refusal would block a legal program. Dropped also: move the
  start off the corner. That changes the start that the user or main chose.
- `sheet/corner.rs` would pass 400 lines: the numbers and their door move to
  `sheet/corner_finish.rs`, re-exported from `corner`.
- Chosen (review of head `c466dc0f6`): the room test of a corner loop
  never samples a piece more sparsely than its 0.25 mm step. A piece that
  needs more than 4096 samples makes the loop "too long to test": it is
  never called clear, it is halved as a loop with no room is, and after
  the last halving it is refused by name ("is too long to test for room,
  even shortened to ... mm"). A loop that halves into range is cut with a
  note that names the reason. Pinned by
  `sheet::corner_tests::a_loop_too_long_to_sample_densely_is_never_called_clear`.
- Why: the old test capped each piece at 4096 samples. Past about 1 m of
  leg, a small neighbour part between two samples was not seen, and the
  kerf cut into it with no refusal. The arc loop reaches the same cap with
  a usual size at a small minimum angle (its radius grows as the turn gets
  flat), so a limit on the size alone does not close the class. Each piece
  that `kerf_law` later samples (4096 at most) is then 1024 mm or less.
- Dropped: an upper limit on the corner loop size at the door. It does not
  cover the flat arc, and any number would be a guess. Dropped also: raise
  the sample cap; it moves the limit and does not remove it.

## PR #5068 rework: exact room test (#5450, maintainer: fix inside it)

- Chosen: the room test of a corner loop tests each chord between two
  samples exactly against the forbidden region (each crossing of a
  region edge splits the chord; each stretch between two crossings is
  tested at its middle). The ride onto the loop and off it (`a` to `x`
  to `b`) is a run of its own, so no chord joins the loop's end to `a`.
  The arc is sampled so that it stands no more than `FIT_TOL` (0.005 mm,
  the chord tolerance of `kerf_law`) off its chords. The test lives in
  `sheet/corner_room.rs` (with the 0.25 mm step and the sample cap), so
  `corner.rs` stays under 400 lines. Pinned by
  `sheet::corner_tests::a_fine_kerf_loop_never_passes_over_a_thin_neighbour_between_two_samples`
  (the audit probe of #5450: kerf 0.2 mm, a 0.06 mm neighbour between two
  samples; RED on the old test, which laid the 10 mm loop over it).
- Why: with a fine kerf the grown neighbour can lie wholly between two
  0.25 mm samples. A step tied to the kerf would still leave a gap for a
  thinner region; the chord test leaves none.
- Kept: the 0.25 mm step and the 4096-sample cap stay, so the "too long
  to test" refusal and its pins do not change.
- Dropped: wait for #5457 (the exact chord test in `kerf_law`). The
  maintainer asked for the fix inside this pull request, and the law
  alone would refuse the whole cut where a shorter loop fits. The two
  tests are the same geometry; when both are on `main`, one can call the
  other.
- Not done here: the room test of the leads (`lead::clear`) samples the
  same way. It is not probed; `kerf_law` with #5457 judges the laid leads
  exactly.
