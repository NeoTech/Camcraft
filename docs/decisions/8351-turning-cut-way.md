## #8351 - Turning rides cut the way the insert leads

**Decided.** Profile Rough, Profile Finish, Multi-Pass, Chamfer, Taper
and Bore read the tool's lathe orientation and cut the way its nose
leads. An orientation that presents the -Z contact (2, 3, and the codes
that present both Z sides: 6, 7, 8, 9) cuts toward the chuck; one that
presents only +Z (1, 4, 5) cuts away from it, the old walk. The default
insert (2) and the default boring bar (3) now cut toward the chuck.

- Toward the chuck, where the part ends at the window's top, the nose
  rapids to a station in front of the bar's free end (the bar's end, or
  the part's when no bar runs past it, plus the nose radius and the
  tolerance), comes down in free air to the first ride radius, and feeds
  along that radius onto the ride. Past the part's end there is no part
  to gouge. Where the part runs on past the window's top, the lead is
  radial at the plunge feed: the time reverse of the #229 exit. The ride
  leaves the window's bottom radially at the plunge feed: the time
  reverse of the old plunge.
- A bore toward the chuck rapids down the axis to the window's top only,
  leads out onto the wall at the plunge feed, descends, comes off the
  wall at the bottom by a radial rapid (as the old ride did at the top),
  and retracts along the axis. The radial rapid keeps the bore's exit
  pick working: it needs a feed followed by a radial rapid.
- The post reads the path itself: a feed that runs along Z and does not
  move off the material (outward on an OD ride, toward the axis in a
  bore) leads with that Z side, and a lead the orientation cannot
  present is refused by name with the orientations that fit. A feed in
  air is not read: outside, at or beyond the setup stock's swept radius
  plus the nose radius (the rapids' radius where it is less, or where
  the setup states no stock); in a bore, on the centred bar's route. So
  the air feeds of start and exit picks above the bar post as on main.
  Facing keeps its own contacts. Known holes of the lead check, none a
  loss against main (which has no lead check): a feed that moves
  outward is exempt as a lift-off, so a +Z cut up a cone that grows
  toward the free end is not read; and a path with no rapid reads every
  feed as air.
- The lead check is the post's alone. The slide stroke check
  (`machine/lathe_stroke.rs`) reads the control point through
  `posting::nose::control_point_path`, the post's conversion with no
  lead check, so the way a ride leads never decides where it is judged.
  Before this (review 1 BLOCKER) the stroke check ran the lead check
  with no stock radius, refused an exit pick between the bar and the
  rapids that the post accepts, and fell back to the nose centre: on
  the built-in Lathe with its Z floor at -40.4, the issue's rough with
  an exit pick at (Z 5, r 25) posted Z-40.8. It is now refused by name
  for the stroke (`lathe_stroke.rs` pins the pair).
- Main's refusal stands for every turned op whose program differs from
  main's (`operation/generate/shadow.rs`). An op differs when its own
  ride cuts toward the chuck, or when a ride ahead of it does (its
  rapids are judged against the cuts of the program ahead, #159). Such
  an op is also generated as main generates it: the same job, collected
  again with the walk away from the chuck for its own ride, the same
  kernel, picks law, verify and rapid laws, and the program ahead read
  as main walks it (each ride ahead toward the chuck is walked away from
  the chuck by its own job, its kernel and picks only, for its cuts).
  When main's run refuses at generation, the op is refused with main's
  own words. When main's run holds the post and the head's does not,
  the head is held too: `RapidInStock` on the head's rapid nearest
  main's convicted move (a rapid both paths share keeps main's index; a
  tie goes to the shorter rapid, so each convicted rapid is named), and
  a path note that the post quotes in place of "rapid move N travels
  through stock": "Held for safety: rapid move N holds the post,
  because the same ride cut away from the chuck rapids through stock:
  its exit rapid, move 26 (Z 0.000 r 16.228 -> Z 0.000 r 20.952, mm)
  travels through stock ... Set a start or exit pick in air, or clear
  that stock with an earlier operation" (machinist words with the
  remedy; no branch or issue number). The head's move N is often in air, so the
  old line named a clear move as one in stock (pre-review r4 SF1, 104 of
  522 held ops). Any other held kind of main's is a generation refusal
  that quotes it. The posted path never changes; only the verdict. This refuses some programs whose own moves are clear,
  for example a finish over a raw bar whose exit pick main's pick law
  refuses, or a chamfer after a Multi-Pass whose walk toward the chuck
  turned down an overhang that main's walk leaves standing. That is
  main's decision kept, not a new one (the safety-floor rule: no case
  where main refuses and the head posts).
  Why not a law that judges main's lost moves on the head's path (the
  previous round): it cannot see main's pick law refusing main's own
  pick move (an exit pick at Z -41, r 24 over the raw bar posted a
  finish main refuses), and it judged against the head's program ahead,
  not main's (a Multi-Pass toward the chuck clears an overhang that
  main's leaves, and the chamfer after it posted where main refuses).
  Why not putting main's exit rapid back in front of each rung: every
  roughing rung is then convicted (the band below the previous rung is
  still uncut when that entry is judged).
  Cost: a second generation for each such op, and one kernel walk for
  each ride toward the chuck ahead of it: about 2x the generation time
  of a default-insert turned op (pre-review r4: a 240 mm job, 505 s on
  main, 1025 s here). The shadow is built only when an op is generated
  (`collect_generating`); the post-time readers of `collect_job` (kept
  parts, finish scope, pocket fit) no longer build it. That saves only
  collection, not generation: the same job timed side by side before and
  after it took 1047 s and 1039 s (Profile Rough 184 s and 183 s,
  Multi-Pass 836 s and 829 s). Main's run is not
  skipped when the head is held by its own law: main's generation
  refusal then replaces the held post (probe seed 7000502: the head
  holds by its envelope law, main refuses the start pick), and skipping
  it would change that verdict. Running main's job on a second thread
  beside the head's would halve the wait; not done here.
  A ride ahead whose walk cannot be collected again (a stale op) is read
  as the head cut it.
- The generation stamp gets a byte only for a ride cut toward the chuck.
  Each ride stored before this change was cut away from the chuck, so a
  stored ride of a tool that leads with -Z (the defaults) reads stale
  and a Generate all regenerates it; a stored ride of a tool that leads
  with +Z keeps its stamp, and its path is still right. An orientation
  edit that flips the way marks the ride stale; one that keeps it (2 to
  6) does not, as #630 pinned.

**Why.** The issue's numbers: orientation 2 rode 480 mm toward the free
end and 0 mm toward the chuck, with the trailing side of the insert.
Machine-tool practice starts a turning pass in front of the free end and
feeds toward the chuck; the orientation chart says which side leads.

**Considered and dropped.**
- A byte only for the way away from the chuck, so that no stored stamp
  moves. A stored ride of the old walk would then read current: Generate
  all would skip it, and only the post's lead check would refuse it. The
  stale state is the true one, and the four committed turning examples
  are rebuilt here anyway.
- A field on each kernel's params struct. It touches 80 test literals
  for no reader; the kernels take the way through `*_way` functions, and
  the old entry points keep the walk away from the chuck.
- Judging the lead in the verifier. The post is where the orientation is
  checked today (#630); the lead check sits next to it.

**Open.** A lead-in at the window's top where the part runs on past it,
and a ride whose bar runs past the window's top on the old walk, still
move radially through bar beside the nose (#229).

With the default insert and the default boring bar, some picks that main
accepts are now refused by name when the operation is generated: an
exit past the free end ("runs along the surface that the pass cut"), an
exit in front of the face such as (Z 5, r 10) ("crosses the part or its
stock to leave"), and the bore picks of the `final_picks` cases ("must
align with the bore ride" / "outside the centred axial approach"). These
are visible refusals, not losses. A stored project with such a pick on a
default-insert ride reads stale (the stamp byte), and Generate all then
fails on it by name; the user moves or clears the pick, or sets an
orientation that cuts away from the chuck.

Where main posts and this change refuses (over-refusal, never a loss):
a random probe of 2,100 documents with picks, against main, found 140
such ops of 4,224 (none in 900 pick-free documents): the lead check at
the post, 52 on a feed toward the free end (+Z) with a -Z insert and 42
on a feed toward the chuck (-Z) with a +Z insert (orientations 1 and 5
included), almost all the feed from a start pick to the ride or from
the ride to an exit pick; the pick law of the new walk at generation,
27 exit picks and 15 start picks; and 4 `RapidInStock` on the
program's own rapids (a start pick with a bar running past the window's
top: the rapids back to each next rung cross the overhang). Some of
the lead-check refusals are feeds in air that the check reads as cut:
it reads air from the setup stock, not from the stock the program ahead
leaves, so a pick feed through material an earlier op already turned
off is refused. Reading air from the program ahead's stock at the post
is not the shadow's machinery (that runs at generation) and is left
open.

**Cost to change.** The way is one enum (`turning::CutWay`) chosen in one
function (`posting::nose::cut_way`); the lead check is one function
(`posting::nose::checked_lead`); main's decision is kept in one module
(`operation::generate::shadow`), which can go once main's walk is gone.

## #8351 - Generation runs the #9212 alone pass again (BLOCKER repair)

**Decided.** `collect_generating` (`operation/generate/shadow.rs`) routes
through `operation::collect_job` instead of calling `job::collect_walk`
directly. Main moved `collect_job` to `operation/member.rs` (#9242) and
the alone pass hangs on it. The merge of main into this branch had no
textual conflict in `shadow.rs` (a new file of this branch), so
generation kept calling `collect_walk`: `job.alone` stayed `None`,
`run_job` skipped the #9212 alone pass, and the carried-stock refusals
of a folder member (drill_prior cut_carry) never ran. The post was not
blocked (the reviewer proved it, coor seq 202464; an outside pre-read,
comment 8109888854, traced the path). `collect_job` is the drop-in: its
main job is `collect_one`, which is `collect_walk(..., None)`, the call
`shadow.rs` made before. The two pins that read the alone pass turn
green: `f0_pattern_ahead::first::a_pilot_that_is_too_narrow_stays_refused`
and `..._stock_that_cannot_be_read_stays_refused_with_many_copies` (both
red at the merge head, in the shield).

- `posting_streams.rs` came back under the 400-line law: the test-only
  `trace` module moved to `posting_streams_trace.rs` through `#[path]`,
  the seam the file already uses for its test module. No production
  logic changed.

**Why.** The function's own doc comment names `collect_job` as its door.
The bypass disabled a safety refusal; the repair restores main's
behaviour for every generated operation, and the shadow of a turned op
still rides on the job the post runs.

**Considered and dropped.**
- Copying the alone logic into `shadow.rs`: two readers of the #9212
  door would then exist, the class this repair removes.
- Extracting the shared `stock_turn_radius` helper to cut the lines of
  `posting_streams.rs`: it touches the production logic of both readers;
  the test-module split meets the law with no behaviour change.

**Cost to change.** The generation entry is one call; when main moves
`collect_job` again, the same line follows.
