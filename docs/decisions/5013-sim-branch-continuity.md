## #5013 - the replayed posed axis takes the nearest letter branch

**What was decided.** The branch choice is ONE shared function,
`cl::pose::nearest_letters(canonical, held)` (moved out of `sim::script`,
where the first round had it private). It considers the canonical
`(A, B)`, the same pair with either letter wrapped by 360, and the other
C=0 branch `(180 - A, B + 180)` with the same wraps, and picks the
candidate with the least letter travel from `held`. `None` (no branch in
play - before the first stated pose) keeps the canonical values, and a
canonical pair with a non-finite letter passes through unchanged.

Every consumer of the letters calls it, each threading its walk the way
the replay does (the first stated pose keeps canonical, a later one
resolves against the held letters):

- `sim::script` (the replay timeline) - as in the first round.
- `verify::sweep::mid_turn_sweeps` (law c3), through its new
  `held_letters` walk - for a single path these are the replay's own seg
  letters, home start included.
- `verify::midpose` - new `letter_poses`, and `intervals`/`turn_intervals`
  now take letters instead of axes; every interval consumer reads them
  (`avoid`, `contact`, `solid`, `posed_steel`, `mesh_steel`/`mesh_posed`,
  `rapids`, `rapids_posed`, `rapids_radial`).
- `verify::rotary::rotary_hits` (the posed-steel radial field law).
- `stock_sim::field_rotary::rotary_chords_law` (the rotary stock chords).
- `post::dump` - the record's commanded A/B/C letters (and the explicit
  return-to-upright zeros) resolve the same way, so the NC carries the
  chosen branch: a machine turns the shortest path between COMMANDED
  letters.

Same-branch programs keep every letter bit for bit: canonical wins ties
(strict `<`), so output moves only where a near-pole flip or an
equivalent-pair wrap actually happens.

**Why.** `axis_to_angles` is a many-to-one inverse. Two poses that the
controller reaches on one branch can read opposite B values, and lerping
between those readings drives the tool through the long arc. The first
round changed the replay only, which left the verdict laws and the posted
NC judging and commanding a motion nobody drew - the review's blocker.
The letters the replay turns, the letters the laws lerp and the letters
the NC commands are now one choice, made in one place.

**What was considered and dropped.** The brief suggested `(A + 180, B + 180)`
as the second branch. Under `cl::pose`'s composition that pair mirrors the
tool through the XZ plane (it flips the Y component); it does not rebuild the
same axis. The equivalent pair is `(180 - A, B + 180)`, confirmed against
`cl::angles_to_axis`.

**Cost to change later.** Small and local: the walk in `cl::pose` and its
calls are the whole change. A future replay that reads the controller's
own joint words can replace this reconstruction without touching the rest
of the timeline.

## The one walk (rework round 4, 2026-12-01)

**What was decided.** The walk is ONE stateful walker, `cl::pose::letters`
(the per-move `Step { to, commanded }`), and the branch choice inside it is
`cl::pose::nearest_letters_in_travel`. Every consumer reads that one
result - the post record (`post::dump`), the replay (`sim::script`), each
verdict law (`sweep::held_letters`, `midpose::letter_poses` and its
readers, `rotary::rotary_hits`), the stock chords
(`rotary_chords_law`) and the machine travel check (`check_path` ->
`pose_problems`). No consumer keeps a private walk. The walker's law per
move, the same in every consumer:

- a C live-tool command commands `A0 B0 Cc` (the record's own arm) and
  hands the walk home;
- a stated axis - RAPID OR FEED ALIKE - commands the axis's resolved
  branch: the first stated pose keeps canonical, a later one takes the
  branch nearest the held letters;
- a stated Z column commands the return-to-upright zeros when the machine
  stands tilted, or at the open of a stream that leans (#3300);
  otherwise it states nothing and holds;
- a move stating no axis commands nothing - the modal hold. The replay's
  old "an unposed cut sends the letters home" read is gone: the NC writes
  no words, so the machine keeps the held letters;
- a move that is nowhere, or whose stated axis is no direction, holds;
  the machine check refuses the corrupt pose by name.

The walker prefers an in-stroke branch: under `RotaryTravel` (the
machine's stated strokes, in the program letters' own sense) a branch
outside every stated stroke is never chosen while a branch inside exists;
when no branch fits, the nearest stands and the travel check refuses it
by name. The travel check judges the RESOLVED letters - the ones the
record commands - never a canonical re-derivation the record does not
carry (the round-2/3 finding: the record wrote A100 on a machine whose A
stroke is -90..90 and the gate read A80). A commanded home (`A0 B0` on
the return) is not judged against the stroke: it is the machine's own
rest state, the reading the `doosan_lone_x_sign` fixture's stroke
centering stands on.

The per-operation boundary is the NC's own truth: the section's upright
return hands the machine home (the modal contract `upright_after_tilt`
stands on), so the post's per-section dump, the per-path laws and each
operation's replay walk all start fresh, and the replay's connector
between two programs draws that return turn. A stated-axis rapid TURNS
in the replay: the record commands its letters, so the timeline paces
and draws the turn (the seg takes the rapid rotary leg).

The strokes reach every consumer that has the machine: the post's
`Dump::rotary_travel` and the check's `Machine::rotary_travel()` (the
full read, sign convention included), the replay's
`Traverse::rotary_travel` (the `.mch` rotary entries plus the
machine-level sign convention), the laws' `VerifyContext::rotary_travel`
(and the avoid spec's, and `RotaryLaw::travel`), and the chords'
`ChordLaw::travel`. A consumer without the machine passes unstated and
resolves on letter travel alone - the walk's LAW is still the one law.

**Why.** Rounds 1-3 closed one path each and the next path stayed open,
because the post, the replay, the laws, the chords and the machine gate
each walked the branch on their own. One walker closes the class: the
letters the NC commands, the letters the timeline turns, the letters the
laws judge, the letters the chords subdivide and the letters the gate
judges are one result.

**What was considered and dropped.** The arm-only rule of rework round 3
(a stated rapid arms `has_posed` but its seg keeps the hold) is dropped:
it left the record and the replay resolving the next lean from different
start letters (round-3 finding F2). Making a stated-axis rapid NOT turn
was considered and dropped for good: the record commands letters for a
stated-axis rapid (the #3300 opening zeros, a stated lean's own words) -
the post could not stop commanding them without moving the byte-identical
goldens, so the replay turns instead. Threading the strokes into
`SolidLaw` and the field view's callers by re-deriving them from raw
machine JSON was dropped: the strokes ride the structs that already carry
machine reads (`Dump`, `Traverse`, `VerifyContext`, `RotaryLaw`,
`ChordLaw`, `AvoidSpec`). Reading the posted letters back in the replay
stays #4500's scope.

**Cost to change later.** Local: the walker's law is one function; the
consumers' plumbing is a field each. #4500 can replace the
reconstruction with the controller's own words.

## Pins

- `cl::pose_tests` - the walker's law itself: the in-stroke preference
  (the return to upright takes home over the [180, 180] swing under an
  A -120..120 stroke), the refusal case, the rapid/hold/no-axis/C rules,
  the #3300 fires.
- `sim::tests::the_one_walk_feeds_every_consumer` - the reviewer's
  multi-operation program (a stated rapid between two leans, a return to
  upright, a tilted op end, a second op): the same letters in the
  replay, the sweep law, the midpose letters and the stock chords; the
  fresh per-op start pinned against the threaded branch.
- `script_rotary::one_walk_letters` - the record twin: the same program's
  commanded A/B letters move for move, the check clean; the round-2
  probe on a -90..90 A machine commands the canonical pair (never the
  unchecked A100); a lean no branch fits is refused by name.
- `a_stated_rapid_resolves_the_branch_the_record_commands` (replay) and
  the post's record pins - the reviewer's F2 path, both sides identical.
- `script_goldens` unchanged (493 tests): same-branch programs keep
  byte-identical output.

## Round 4 rework (this PR's merge with main and the supplemental round)

The stroke source, the JointTrack resolution and the C words, one law each:

- **The replay's strokes** come from the same machine document the post
  walks: `Traverse::from_machine` now reads the mirror's own keys
  (`travel` as the array `[lo, hi]`, `signConvention` per rotary and at
  the top level, the snake words and the legacy camel word), next to the
  raw file's object and pointer forms. Pinned by
  `app::tests::replay_strokes` - `from_machine(&machine_value_for(&m))`
  vs `post::dump`, the same letters on an A -90..90 machine.
- **The JointTrack** (#4417, merged to main in the conflict) and the
  walk's letters are one state: `pose_problems` judges the walk's
  `step.to` letters and steps the track with `JointTrack::step_letters`
  (the same `Chain::solve` the prelude's `chainAngles` runs), never a
  canonical re-derivation. Pinned by
  `the_posted_joints_are_the_judged_joints_after_a_branch_change` - on an
  AOuter chain the check's refusal names the joint word the NC carries,
  never the letter word.
- **A C live-tool word** commands the SPINDLE's angle and nothing else:
  the record's arm hands the A/B pose home (`A0 B0 Cc`), but the pose
  the field laws, the radial rapids, the sweep and the replay's tool
  orientation lerp is THE POSE WALK (`cl::pose::pose_walk`) - the same
  walk with the C words down - so a C-stamped radial program keeps its
  tilt (the upright zeros are the machine's vacuous A/B words, no pose
  the head turns through). This clears the legal C live-tool programs
  the round-4 supplemental saw refused (705 rapid-through-stock and
  shank warnings): `c_axis_live_world` passes 3 of 3 again.
- **The fixture steel laws** (`posed_steel::sweep` and the mesh law's
  own poses) read the machine's strokes like every other consumer - the
  supplemental's S2 class. Pinned by
  `the_steel_laws_sweep_the_walks_own_branch` (red when the strokes do
  not reach the sweep), which extends the class pin.
- The full-turn wrap's refusal names the branch the record commands
  (the A word on a head that cannot reach under), so
  `rotary_verify`'s expectation moved from the canonical B word to the
  walk's A word; the program is still refused.
- `sim.rs` split along the test seam: the tests live in
  `sim_tests.rs` (743 lines remain in `sim.rs`, still over the
  400-line rule - a further split is a follow-up).
- The PR title: the change posts the A/B words, so it is
  `fix(post)!` (breaking post-output change), not `fix(sim)`.

Dropped: making the stated-axis rapid TURN in the replay's tool pose
(the pose walk keeps the rapid's hold; the record's own arm owns the
NC words), and carrying the C word in the pose consumers (it convicted
legal live-tool programs).

## Round 5 (format pass, 2026-12-01)

Chosen: the format debris (BOM, mojibake, trailing blank lines, the split
SolidLaw literal) tidied in place, and the `replay_strokes` reason moved
into the PR body instead of a move into an existing directory suite.

Why: no directory suite covers the replay's stroke domain (the pin reads
only app re-exports; `posting.rs`'s world fixtures carry nothing it needs),
so a move would misfile the pin or stretch a suite; the body reason is the
rule's own second home for a top-level file. The round-4 note that the BOM
was fixed was wrong until now: this pass actually removes it.

Dropped: folding the pin into `posted_gates` or `machine` (domain stretch),
and fixing the file-length follow-ups (the reviewer left them unblocking).

## Round 6 (the motion literals, 2026-12-01)

Chosen: the class closes in two constructors, `AvoidSpec::new(items,
cutter, clearance)` and `SolidLaw::new(step, allow, hole_walls)`, both the
machine-less form (`RotaryTravel::unstated()`), not per-literal field
edits. Every machine-less literal in every crate now calls them (65
sites: the 41 that broke the `camcraft-motion` test build - lib,
adaptive2d, entry_links, machining2d, machining3d - and the 24 that
spelled `travel`/`rotary_travel: Default::default()`). The literals that
carry a real machine's strokes stay literals: `operation::avoid`,
`nc_sim::checks` and `verify::engine` build them.

Why: a constructor closes the class for every future field of the two
laws in one place, which the round-4 review offered as the alternative;
a `Default` was dropped because `AvoidSpec` has no honest default cutter,
and a constructor keeps the fields a caller must think about in its
signature. The split-literal shape debris the review named (the app and
sim test files) is gone with the literals, so no whole-file `rustfmt`
pass was run: those files are not rustfmt-clean at `main`, and a
full-file pass would pull unrelated churn into this fix. The doubled
sentence in `post::machine::judge`'s doc comment is fixed.

Dropped: `..Default::default()` at the literals (keeps every future
field open at every call site), and converting the three real-stroke
literals to a builder (no call site needs one today).

## Return after the revert (#5239, 2026-12-09)

**What was decided.** PR #5014 returns as an exact revert of the revert
73a4d127 (same patch-id), merged with main, with the two pins that #5239
named updated, each change tied to the one-walk letter rule:

1. `examples/first-continuous-4axis-part.nc` (pin
   `continuous_4axis_part::the_committed_project_posts_the_committed_program`),
   regenerated with `WRITE_GOLDEN=1`. 131 of 2866 lines move; no X, Y or
   Z word moves. 95 A words move by exactly one 3-decimal step (0.001 deg,
   e.g. `A-64.008` -> `A-64.009`); 32 lines move only their G93 `F`, which
   is the inverse time of the changed A delta of that line or its
   neighbour; 4 lines in two passes (A75.468/75.469 and 255.468/255.469)
   now state an A word one step off the held word, so they go to G93.
   Cause: the walk (`cl::pose::letters`) reads the letters of the UNIT
   axis (`normalize_axis` before `axis_to_angles`), the same letters the
   replay turns and the machine check judges; the old dump read `asin` of
   the raw cached axis of the project file, which is rounded and not
   exactly unit. The guide page and its A-count picture follow the
   program (A minimum -85.708 -> -85.707; the site test reads it).
   The comparator `wrapped_nc::compare` was NOT widened.
2. `microarc_test_part::document_post::wrapped_document_post_matches_the_setup_post`:
   the default Fanuc post no longer refuses the microARC wrap. The pin now
   asserts that it posts, writes no B word, turns A past 180, and that
   each of its A words is an A word of the PathPilot program (one branch).

**Fanuc wrap safety review.** The dropped refusal was
`tilted move commands B - the machine states no B rotary`
(`assets/posts/fanuc.cps`, `missingLetter`). It fired because the
canonical letters fold a tool-from-below pose of the wrap (az < 0) to
`A x, B 180`. `Ry(180)·Rx(x)·z = (0, -sin x, -cos x) = Rx(180 - x)·z`, so
the same tool axis is `A (180 - x), B 0`, which the A-only microARC can
turn. The walk commands that branch, so no B word reaches the dialect
and the refusal has nothing to refuse. It was a refusal of a letter
artifact, not of a pose the machine cannot hold. What still guards: the
dialect's `missingLetter` refusal for any non-zero B or C (pinned by
`script_dialects::fanuc_post` and `fourth_axis_pose`, both green), the
`chainAngles` travel and broken-branch refusals, the machine check that
judges the walk's own letters against the stated strokes
(`machine::check`, #5014), and the verification gate (no problem on this
document). Evidence from the posted programs: the Fanuc A words span
-90..267.67, the PathPilot words the same; within an operation the
largest A step between Fanuc lines is 7.879 deg (no 180/360 flip); the
only larger step is the `G00 A0.` unwind after `G28 Z0`. Verdict: safe
to drop; the refusal is not loosened, its input is corrected.
Out of scope, unchanged by this PR: the Fanuc dialect infers RTCP
(G43.4) from a stated tilt rotary when the machine file states none, so
it posts TCPM for a PathPilot machine when the user picks Fanuc; that
holds on main for the indexed ops too.

**Considered and dropped.** Widening `wrapped_nc::compare` to accept a
neighbour's feed change (loosens a pin for every later change); keeping
the Fanuc refusal by re-deriving canonical letters in the dialect (would
refuse a pose the machine can hold and split the letter read again).

**Cost to change later.** The goldens regenerate with `WRITE_GOLDEN=1`
and `site/tools/first_continuous_4axis_pictures.py`.

## 400-line law on the return (quick pass of PR #6281)

**What was decided.** The formatting reflow that #5014 had brought into
files it touched is undone; each file keeps main's style, and the diff
carries only the walk. `verify/posed_steel.rs` (369 -> 388) and
`verify/rotary.rs` (400 -> 400) stay under the line. The moved sim unit
tests (884 lines in one new file) split along the timeline's seams:
`sim_unit_tests.rs` (the traverse and script basics),
`sim_timeline_unit_tests.rs` (letters a move commands, holds and turns)
and `sim_branch_unit_tests.rs` (the branch through the poles, leg windows
and the work line). `sim.rs` goes from 1519 on main to 962.

The few call-site lines in files that were already over 400 on main are
accepted. Each line threads the machine's strokes to the one walk, and
splitting the file is out of scope for this issue:
- `app/src/nc_sim/mod.rs` 401 -> 402: the strokes passed to `verify_sections`.
- `app/src/operation/job.rs` 686 -> 692: the `rotary_travel` field of the
  verify context and where it is read from the mounted machine.
- `app/src/posting.rs` 1772 -> 1776: `Dump::rotary_travel` from the machine.
- `app/src/operation/generate.rs` 5433 -> 5442: the strokes passed to the laws
  that generation runs.
- `app/tests/rotary_verify.rs` 935 -> 940: the refusal now names the A word
  that the record commands (the comment says why).
- `sim/src/verify/types.rs` 695 -> 698: the `rotary_travel` field and its
  default.

**Why.** A split of these large files along a seam is its own change. It
would move code that this issue does not touch.

**Cost to change later.** None beyond the split itself.
