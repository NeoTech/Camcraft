## #7575 - the rotary verify reads the flute against the part

**What happened.** The radial field law of the rotary kinds
(`operation::rotary_law::rotary_into` → `verify::rotary_hits`) used
the flute only to carve the standing radius `M`. It judged the shank
and holder bands (`ShankHit`) and the rapids (`RapidInStock`), but
never the flute against the part. The #7566 probe proved it: a ball
laid flute-first on a 50 mm flat of the R19 obround, moved 0.05 mm and
then 0.5 mm into the flat, was silent. At 2 mm it was reported only
because the shank then met the arc. Today's rotary kinds cut with the
ball tip on a radial pose, where the kernels' proofs keep the flute
clear, but a pose that brings the flute down to the part (a lateral
shift, a lean, the side contact of #7565) had no verify behind it.

**What was decided.**

- `Field::carve` walks the cells of each of the flute's carving solids
  (the ball, the flute cylinder up to `flute_len`). The same walk now
  reads the flute against the part's own radius `P`, which no cut
  lowers: each piece SHRUNK by `flute_allow` (`Shape::shrunk`: a ball's
  radius less the budget, a cylinder's radius less it and a free flat
  bottom raised by it) that enters below `P` on any ray is the flute
  more than `flute_allow` deep in the part. This reads every rotary
  feed sample, whatever the pose.
- Why the shrunk flute. A point of the shrunk flute inside the part is
  a part point with the whole `flute_allow` ball around it cut away:
  the cut stands more than the budget off the model there, along the
  face's own normal, whatever face it is. It is exact for a plane at any
  angle to the ray (a flat far off the crown, a 45 degree flank: a
  radial-only read put a flute 0.009 mm into a flat at 0.018 mm, past
  the budget) and for a wall normal to the axis, which no ray reads
  (a shoulder: the ray just past the wall reads the higher step's top).
  The first head of this PR read the radial depth times the cosine of
  the facet `P` was read on. At a shoulder that facet is the higher
  step's top (cosine 1), so a flute standing inside its budget against
  the wall read the whole step height: an internal pre-review measured
  a false blocking `Gouge` at 7 of 50 wall stations across a cell
  (budget 0.05 mm, 0.03 mm in) and 17 of 50 (0.1, 0.08). The shrunk
  read is silent at all 50 there and needs no normals.
- A pre-filter keeps the cost: a shrunk entry below `P` puts the whole
  piece's entry more than `flute_allow` below `P` along the same ray
  (or on the axis), so most cells stop at one subtraction. The on-axis
  arm matters only where the part stands within the budget of the axis
  on the ray (pinned on a rod thinner than the budget). The foot of the
  flute cylinder on the ball's centre and the flute's top (where the
  shank goes on) are not shrunk: ball and flute cylinder are a capsule,
  and the capsule eroded by the budget is exactly the shrunk ball and
  the thinner cylinder with its foot left on the ball's centre, so the
  union of the shrunk pieces is the shrunk flute (exact there).
- A piece too thin to shrink (radius at or under the budget) keeps the
  radial read on the rays it crosses. That read is not only an
  over-read. Beside a wall it gives false gouges inside the budget (an
  internal pre-review, shoulder stations across a cell: r 0.04 mm at a
  0.05 mm budget, tangent 1 of 50, 0.025 mm in 6 of 50, 0.045 mm in 10
  of 50; r 0.1 at 0.1: 0.05 mm in 11 of 50, 0.09 mm in 19 of 50). And
  like any flute narrower than a field pitch it is seen only where a
  ray passes through it: r 0.04 at a 0.05 budget, 0.1, 0.2 or 2 mm
  into a flat away from the rays, is silent, as on main. It is kept, not refused: a
  refusal (`Unjudgeable` for such a tool) would block micro-tool rotary
  programs that main posts, which is a policy change and not this one.
  Pinned where a ray crosses it
  (`a_tool_no_wider_than_the_budget_keeps_the_radial_read`).
- `flute_allow` is the operation's finish budget,
  `tolerance.max(GOUGE_TOL)`, tightened by the model's excess like the
  other two allowances. A cut may stand that far off the model, as the
  envelope law's gouge gate allows for a 3-D finish. A non-finite or
  negative `flute_allow` is a law that cannot judge the flute: the path
  reads `EnvelopeUnjudged { why: Unjudgeable }` at the first cut, as
  main's #7156 reads a dead step, never a pass. It holds the post. (The
  first head of this PR said `Gouge` there; main's #7156 moved every
  could-not-judge arm of this law to `EnvelopeUnjudged`, and this
  refusal follows it.)
- The finding is the existing blocking `Warning::Gouge { at }` ("move N
  cuts past the finish surface"). There is no new variant, so the cache
  format does not change. One warning per move: a band hit on the same
  move keeps its named `ShankHit`, so the verdict of every case that
  was convicted before stays the same. That holds for a band hit in
  standing stock too (`ShankHit { part: false }`): it outranks a flute
  gouge in the part on the same move, and the gouge shows once the
  crash is cleared. The post is held either way. The order stays: a
  band in standing stock is a shank or holder crash, more severe than
  the gouge, and a reorder would hide it. A flute gouge outranks the
  pose-sweep `SweepHit` (both block the post).
- The read rides the carve's own walk of the cells: each flute piece is
  read on a ray where the carve gathers its interval. The carve rule
  and its hash map are main's, unchanged. A first cut sorted
  the intervals into a vector instead, and that cost 25 % on the
  oval-scale verify (13.5 s → 16.8 s for 1,984 moves in the test
  profile, three interleaved runs of each binary). Read in the walk it
  costs 0.5 % (13.49 s → 13.56 s); the shrunk read's cost is in the
  PR body.
- A legitimately side-cutting program stays silent: a flute that rides
  the part within the finish budget (the Contact mode of #7565/#7566)
  is read at its depth along the face's normal, and tangent contact or a
  depth inside the budget is no gouge. Pinned off the crown, where a
  radial read would over-read
  (`the_flute_depth_is_read_along_the_flats_normal_not_the_ray`), and
  against a shoulder wall swept across a cell.

**Limits, stated.** Every limit below is a case main does not judge
either: the flute read only adds detections. Numbers from an internal
pre-review of this PR.

- **Row pitch, walls normal to the axis.** The field reads ray
  centres. The row pitch is `(vhi−vlo)/ceil((vhi−vlo)/cell)`, at most
  `cell` (0.25 mm in the app; `Field::build` grows the cell ×1.5 per
  step while the field passes 2,000,000 cells, e.g. 0.375 mm for a bar
  80 mm in radius and 400 mm long). A flute into a wall normal to the
  axis (a shoulder) is missed up to `budget + one row pitch`: it is
  read only at wall stations a row centre reaches, and the share of
  stations it is caught at is `(depth past the budget) / pitch`
  (stepped shaft, 100 stations across one 0.25 mm row, budgets 0.01,
  0.05 and 0.1 alike: 0.01 mm past 5 of 100, 0.1 mm past 41, 0.2 mm
  past 81, 0.249 mm and more 100 of 100). Main catches 0 of 100 in the
  same sweep, at every depth up to 2 mm.
- **Column pitch, walls that hold the axis** (a keyway, a flat's side):
  the band is one column pitch at that radius (`cell·ρ/rmax`). Budget
  0.05 mm, part turned through 50 phases: 0.05 mm in 0 of 50, 0.1 mm 14
  of 50, 0.15 mm 34, 0.2 mm 49, 0.3 mm 50. Main 0 of 50 throughout.
- **Thin flutes.** A flute whose `r − flute_allow` is under half a
  pitch can pass between the samples at any depth: a 0.2 mm radius
  ball at a 0.1 mm budget, 1 mm into the crown flat, fed along the
  axis with its samples midway between rows, is silent (main is silent
  too). A gouge narrower than a pitch between two rays (a thin fin) is
  not seen either, as for the bands.
- **The off-diagonal sweep reads no flute.** The pose sweep over path
  fraction × turn fraction (a head that reaches its lean before or
  after the table) judges the bands and the rapids only; the flute is
  read on the synchronised samples of every move. A flute read at the
  off-diagonal poses would need a read that does not carve `M`, and a
  false-gouge check: those poses pair a lerped tip with an
  unsynchronised lean, so a correct lean-changing pass that rides the
  part stands off its true contact by up to about `r(1−cos Δφ)` (0.4 mm
  for r 3 at 30°), far past any budget.
- **Cone, dove and zone tips, and the bull-nose corner,** are not
  judged by the flute read, as on main. The read takes the carving
  solids: a bull nose by its flat core, a cone, dove or zone tip not at
  all (a cutter of only those reads nothing). Reading the bull nose by
  its enclosing cylinder would stand `cr(sinφ+cosφ−1)` below the torus
  at lean φ (0.37 mm for cr 1 at 30°) on a correct pass: a false gouge.
  A fail-closed `Unjudgeable` for these tools would block programs main
  posts; the fail-closed law covers a tool the law cannot model, not
  one it reads with fewer solids.
- The part is read solid from the axis out to `P`, so the read is
  exact where the part is solid from the axis out to `P`; a flute in an
  undercut that a ray crosses twice reads as in the part (an
  over-report). Across a convex edge of the part the shrunk read is the
  depth of the deepest part point under the cut, which is the cut's
  distance from the model there.
- The cosine read of the first head had the same row band, starting at
  the wall instead of at the budget, and paid for it with false gouges
  inside the budget.

**Follow-up idea (not in this PR, no date).** The shrunk read on an
exact ray never false-flags, so denser rays can only add true
detections. Where `P` steps by more than the budget between a cell and
its neighbour row or column, cast the part again on sub-rays across
that cell and gouge if any sub-ray's shrunk entry stands below its own
`P`; for thin flutes, cap the feed sample step at `r − flute_allow`.
That would narrow the wall band to a fraction of a pitch at a cost only
where a flute stands next to a step. Reading a cone by an inscribed
solid and a bull-nose corner by a ring of spheres of radius `cr` on the
corner circle (inside the torus, shrunk by the budget) are the
matching ideas for the tips.

**Considered and dropped.**

- A new `FluteGouge` variant with a spot and a depth. `Gouge` is the
  verdict word for a cutter in the finished part, and it blocks the post.
  A new variant changes the cache format and every match site for no
  change in the verdict.
- Allowing only `GOUGE_TOL` (0.01 mm). The rotary kernels place the
  points within the operation's tolerance, and the verify lerps the tip
  straight between them, so a straight chord over a curve could read as
  a gouge. The finish budget is the promise the operation states.
- An exact mesh distance from the flute capsule for each flagged
  sample. It costs a facet search per sample; the shrunk read costs one
  more ray interval on the few cells past the pre-filter.
- The radial depth times the facet's cosine (this PR's first head): a
  false blocking gouge at a shoulder wall for a cut inside its budget
  (above).
- Reading `P` at the neighbouring rows too, to close the station band
  at an axial wall: it convicts a flute standing inside its budget
  beside the wall again (the higher row's `P` is not where the flute
  is). Dilating the sample by half a cell does the same (a tangent ball
  flagged whenever a row centre lies within half a cell past the wall).
- Ranking a flute gouge over a band hit in stock: it would hide a shank
  or holder crash in standing stock (above).

**Pins.** On main's own fixtures. In `operation::rotary_law_flute_tests`
(the obround of #7565, through `rotary_into`; a module of its own so
it and #7664's pins in `rotary_law_tests` do not touch):
`a_flute_in_the_part_is_a_gouge_that_blocks_the_post` (0.02, 0.05 and
0.5 mm into the flat are a `Gouge` that blocks the post; 2 mm keeps its
`ShankHit`, which also blocks), `a_flute_in_tangent_contact_is_silent`,
and `the_flute_budget_is_the_finish_budget_less_a_coarse_models_excess`.
In `verify::rotary_flute_tests` (a square bar, flats 6 mm off the
axis, a stepped shaft and a tapered bar):
`a_flute_below_the_parts_surface_is_a_gouge_and_at_the_budget_silent`
(on the crown and 4 mm off it), `the_flute_depth_is_read_along_the_flats_normal_not_the_ray`,
`the_flute_read_does_not_hang_on_the_facets_winding`,
`a_flute_budget_no_number_holds_fails_closed` (`EnvelopeUnjudged`),
`a_flute_gouge_is_never_ranked_under_the_sweep_finding`,
`a_band_hit_on_the_same_move_keeps_its_named_finding`,
`a_flute_against_a_shoulder_wall_is_read_by_its_depth_into_the_wall`
(the 50-station sweep: 0 inside the budget, 50 a cell past it),
`a_flute_cylinder_in_the_part_is_a_gouge_with_the_ball_clear`,
`a_flat_end_mills_bottom_is_read_by_its_depth_too` and
`the_flute_read_holds_at_every_station_angle_and_lean` (across the
column wrap, upright and leaning),
`a_tool_no_wider_than_the_budget_keeps_the_radial_read` (r 0.04 at a
0.05 budget on the row centres: 0.06, 0.2 and 2 mm in a `Gouge`; 0,
0.03 and 0.045 silent) and
`a_ball_across_the_axis_is_read_where_the_part_is_thinner_than_the_budget`
(the on-axis arm).

**Cost to change later.** Low. One field allowance, one read in the
carve, and one shrunk interval on the cells past the pre-filter. A named flute variant can replace the
`Gouge` word later, with no change to the law.

## #7667 - the rotary verify reads the letters that the post writes

**Found.** With main after #7508 (Rotary Contour rings on non-round parts),
the flute read gave 10 `Gouge` findings on
`rotary_contour_rings_hold_the_stepover_on_an_ellipsoid`, one at each ring
step that ends on the axis ±Y. The pose letters jump there: A -84.375 B 0 at
the start, A -90 B 180 at the end (B is free at A = ±90, and `atan2` reads
one side as 0 and the other as 180). The law lerped the letters, so the axis
leaned up to 3.3 degrees along X and the flute stood 0.152 mm in the part.
With the axis turned about X the same steps are 0.006 to 0.008 mm clear.

**Which motion is the real one depends on the machine.** The stream carries
`axis_to_angles` as it is, B 180 included. Then:

| Machine | What the posts write in the cut | Does B turn? |
|---|---|---|
| One A rotary about X | Tormach, Haas, LinuxCNC: one angle about X, counted on the short way. Fanuc and Doosan refuse the letter B by name | no |
| A and B, A outer | Fanuc, Doosan (`G43.4`): the joints of `Chain::solve` | only where the solver changes branch |
| A and B, B outer | the letters as they are: `A-90. B180.` | yes, 180 degrees in the block |
| Nest not stated, other letters, no machine | not known | taken as yes |

Other shipped paths to a turned pose are read by the letters, as on main:
the Haas trunnion pass (an A along X that carries a rotary along Z) and the
index rapids that Mach4 writes before a cut. So the 10 findings are false on
the A-only machine and true on a B-outer pair.

**Chosen.** One rule: the verify reads the words that the post writes
(`verify::rotary_pose`). `operation::rotary_turns` names them from the
setup's machine; the law steps them over the path as the post does and lerps
each word on its own line. The same poses go to every check of the law
(flute, shank, holder, sweep, rapid). Verify and post agree because they
share the code or its rule: `Chain::solve` with the held joints for the
pair, `cl::x_tool_angle` (moved out of the machine check, which reads it
too) with the posts' own rounding for the lone A.

**Fail closed.** Where the words are not known - the last table row, a pose
out of the rotary's reach, joints out of the travel, no continuous branch, a
C-axis live-tool move - the letters are lerped as on main, so no finding of
main is taken away there.

**Two arcs where the posts can differ.** The machine does not name its post.
Tormach, Haas and LinuxCNC write one angle about X, counted on the short
way, also on a machine that has a second rotary; Fanuc and Doosan write the
joints. So on an A-outer pair a move is read by the joints and, where these
turn B or turn A another way round, by the one angle too: a rapid from 170
to -170 about X turns the joints 340 degrees over the top and the one angle
20 degrees underneath. A half turn in one move (180 degrees within 0.01) is
read as on that machine (the letters on a lone A, the joints on a pair) and
on both sides: Fanuc and Doosan write A-90 then A90, the others round, where
float dust picks the side. The other arc is judged on a copy of the field,
so it adds findings and takes no standing stock away. So on these two
machines the verdict covers both kinds of post.

**The A-outer pair still reports its branch change.** On 200 degrees of
travel a whole ring cannot stay on one branch; the block that comes back
upright writes A0 B0 from A-174 B180, and that turn of B is in the posted
words. The post refuses such a program already.

**The machine is judged live.** A machine is no part of an operation's stamp
(the M2.3 law: "load the roomy one and the same program still posts"); the
post's gate reads it here and now. The chain follows that law:
`operation::rotary_live` runs the radial law again on the chain that is
mounted now, for the post, the verify tool and the operation rows alike (the
live read of #5769). It runs only for a path with a move that two chains can
turn differently (`verify::rotary_turns_matter`), keeps each verdict by
stamp, path and chain (a refused read is not kept), only adds findings, and
fails closed when the inputs cannot be read. So a program judged clean on an
A-only machine is refused on a pair with B outer and posts again on the
first machine, with no regenerate. A finding of the generate stands until
the next generate. The law's runs are remembered by their full input for all
threads, so the read after a generate on the same machine costs no second
run.

**The stamp.** A rotary cache judged before the flute read may hold a clean
verdict on a program that gouges, so each rotary kind reads Stale once
(`stamp_7575`). The four example projects with a rotary operation are
stamped again; their programs do not change.

**Dropped.** Holding B at A = ±90 for every machine (the first head of this
refresh, `f9ed70caf7`): it hid the real B turn of a B-outer pair, the shank
finding of main with it, and the program posted. Holding B in the pose
itself, before post and verify read it: it changes the posted program of
every 5-axis machine; it stays a possible later improvement, as such a pair
now refuses these rings. The chain in the stamp: it made a program out of
date for each other machine, against the M2.3 law, and seven tests of main
said so. Loosening the flute budget.

**Limit.** On a pair with B outer, and on a machine whose chain is not
known, a post that writes one angle about X turns another arc than the
letters that are read, as on main. A feed of half a turn whose letter B
jumps carves the stock along the letters, as on main. A post script of the
user's own that turns an A-only machine by other words than one short-way
angle is not read. The replay timeline turns the letters on an A-only
machine, as before. After a change of the machine, and after a document is
opened, the first read of such a path runs the law on the thread that asks
(0.1 to 1.9 s for each operation of 1,000 to 20,000 moves, measured on the
catalog cases in a release build).

**Pins.** `verify::rotary_pose_tests` (flute and shank beside a wall on each
chain, a flute really in it, a step across ±Y, A counting on, the refused
poses, both sides of a half turn, the long and the short way of a pair, a
C-axis move), `operation::rotary_turns`, `rotary_live` and `stamp_7575` tests, and end to
end `operations::rotary_contour_chain`: the lone A posts without a B word, B
outer reports 10 and the post refuses, A outer reports only where its joints
turn B, and a changed chain is judged again.

**Cost to change later.** Low. A machine whose post learns other words is
one more arm of `RotaryTurns`.
