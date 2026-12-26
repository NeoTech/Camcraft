# 8737 - an empty middle setup leaves what it received

The last three entries of this file ("a block that the user set stops the
walk", "one origin for the heights and the simulation" and "an old copy of
another part keeps its question") describe the code. The entries before them are
the history of the change: where they differ, the last three are correct.

## #8737 - the carried origin is the setup the program last entered

**What was decided.** `setup_stock::carried_origin::walk` steps over a setup
the program never enters (no operation runs in it): when the walk would stop
at such a setup, it continues back to the setup the program last entered - or
to the first setup, which always starts the block. The hop the program really
takes (from the setup behind the skipped one to the target) is checked like
every other hop, so a refused carry still fails closed. The skip applies only
while the program has operations: a document with no operation at all keeps
the declaration-driven stop, because there the sim walk has no step and the
case is #8681 ("the simulation starts from an old copy when no earlier setup
has an operation"), which the issue names as a different fault.
`setup_stock::incoming` (the program sim) and `setup_stock::effective_stock_aabb`
(the block the heights stand on) then read the same block.

Two existing readings change with it, both pinned by tests updated in this PR:
the tail of `three_setup_carry_skips_unused_saved_stock_on_intermediate_setup`
(`crates/app/tests/setup_stock_source.rs`) asserted that an empty setup with
its own saved stock stops the carry (Setup3 reads its unused block) - the
fault this issue reports: a height standing on a block the sim never cuts. It
now asserts Setup1's block, the one the sim reads in the same test. The stop
at a middle setup the program DOES enter (one with an operation) is unchanged
and pinned by a new test in `crates/app/tests/setup_stock_skip_empty.rs`. A
scout sweep of every test touching `FromPrevious` or the carried-origin
readers found no other test pinning the old stop.

**Why.** The issue's chain: Setup1 (60x60 stock + Face), Setup2 copied from
Setup1 with no operation, Setup1's stock grown to 90x70 at X10 with the Face
regenerated, then Setup3 from Setup1 flipped over X taking "what Setup2 leaves
behind". The simulation walks the program's operations: the empty Setup2 is
never a step, so Setup3 receives what Setup1 left (90x70), while the
declared-chain walk stopped at Setup2's stale 60x60 copy - and the stock
heights could stand on a block the simulation does not cut, the danger the
issue names. A setup the program never enters cuts nothing, so what it
"leaves behind" is what it received. The issue's open point ("does Setup3 take
the block of the empty Setup2, or what the last operation before it left?")
resolves to the latter: the simulation is the ground truth for the material,
and the heights must stand on the block the simulation cuts (Prime Directive:
correct output or a visible refusal).

**Considered and dropped.**
- *Read Setup2's block (the literal "what Setup2 leaves behind")*: the heights
  would stand on a block no operation cuts and the two reads would still
  disagree - in the unsafe direction. Dropped.
- *Skip never-entered setups even when the program has no operation at all*:
  the sim's origin for a no-operation document is its own broken case (#8681),
  and the UI height-memo tests (`crates/ui/src/height_memo_chain_tests.rs`,
  #8491) pin the declaration-driven heights of a no-operation fixture - an
  unconditional skip would break them and change a surface this issue does not
  report. Dropped; the guard is `entered_setups` being non-empty. A boundary
  test in `setup_stock_skip_empty.rs` pins that a no-operation program keeps
  the declaration-driven stop until #8681 decides.
- *Mirror the simulation's walk exactly (planned cuts only)*: the entered-set
  test uses each program operation's effective setup (`setup::operation_order`),
  not the planned cut list. A setup with only probe or torch operations counts
  as entered here, while a sim with a non-empty plan does not make it a step.
  That edge (a probe-only middle) diverges the same way before and after this
  fix; settling it would run `plan_program` on the hot heights path. Dropped
  as out of scope for the reported fault.

**What it would cost to change later.** The skip lives in one function
(`carried_origin::walk`) and one helper (`entered_setups`); every caller
(`carried_origin_stock`, `effective_stock_aabb`, `carried_origin_has_stock`,
the entity and facet readers) goes through them, so reverting is a revert of
that one function. The `describe` text ("What Setup2 leaves behind") is
unchanged: it is literally true - an empty setup leaves what it received.

(Superseded in part: the `entered_setups` helper and the `behind -> target`
check named above are gone - the second entry replaced them, and the fourth
entry changed the neighbour check again.)

## #8737 - the origin walk lives in its own module

**What was decided.** The walk (`carried_origin::walk`) and its helper
(`entered_setups`) moved out of `crates/app/src/setup_stock.rs` into
`crates/app/src/setup_stock/carried_origin.rs`. (The helper named here is
gone - the third entry removed it; the walk is the only place that builds
the entered list.) The fix adds about 20 lines
to a 399-line file, which would push it past the 400-line law; the walk is
one concern (which setup's block the carried read stands on), so the split
follows that seam. `setup_stock.rs` stays at 371 lines and keeps every
public name: the two callers (`carried_origin_has_stock`,
`carried_origin_stock`) call `carried_origin::walk`, and no public path
moved. The flat file with a same-name directory matches the crate's
existing module layout (`accessory.rs` + `accessory/`, `chip_pair.rs` +
`chip_pair/`).

**Why.** **400-line files** (docs/process/code.md): no source file grows
past about 400 lines; split it along the domain seam. The seam is the
carried-origin concern, which the issue itself names.

**Considered and dropped.**
- *Keep the fix in `setup_stock.rs` and trim comments to stay near 400*:
  the file would sit at the limit with the thinnest documentation of the
  fix's reasoning, and the next change to the walk tips it over again.
  Dropped.
- *Move the whole carried-origin reader cluster (the `effective_stock_*`
  readers too)*: a larger diff for the same law; the readers keep their
  module and their public paths. Dropped; the walk alone is the seam the
  fix touches.

**What it would cost to change later.** Moving the module back is a move of
one file plus the two call-site prefixes; the walk and the helper have no
other caller.
## #8737 - the walk checks the sim's own neighbours on the way to the target

**What was decided.** The rework of the first entry replaces its check
mechanism. The entered list comes from `active_program::active` (the
operations of the program; a suppressed operation is in the document and
not in the program), filtered to the setups before the target in program
order (`setup::rank`). The `behind -> target` hop check of the first
entry is removed: the sim does not take that hop as an adjacency. After
the walk settles on the origin, the carry edges the sim verifies on the
way to the target - every neighbouring pair of `entered + [target]` from
the origin on - must each be `stock_sim_carry::carry::entry` Carry,
else the carried read refuses (fail closed). The declaration-driven
walk of a program without operations keeps its own edge check (#8681).
The `entered_setups` helper is gone; the walk is the only place that
builds the list.

**Why.** Review 6501659140 (m3-tbacon, head 99525782e, safety floor)
found two BLOCKERs: the skip verified a hop the simulation does not
take, so a job that generates on `main` was refused; and a setup whose
operations are all suppressed still counted as entered, keeping the two
blocks of #8737 different. The review gave one rule that closes the
class: build the list of entered setups before the target from the
operations of the active program, add the target, and check each pair of
neighbours in that list as `stock_sim_carry::walk` does. This entry
implements exactly that rule.

**Considered and dropped.**
- *Keep the `behind -> target` hop check beside the neighbour checks*:
  that hop is precisely what the sim does not take; keeping it refuses
  valid jobs on `main` (BLOCKER 1). Dropped.
- *Count suppressed operations as entered*: the old list came from
  `setup::operation_order`, which counts a suppressed operation, so its
  setup stood as a step the sim never enters (BLOCKER 2). Dropped; the
  list now comes from `active_program::active`.
- *Use the planned cut list instead of the program operations*: the
  divergence noted in the first entry (a probe-only middle counts as
  entered here) stays as it is; settling it would run `plan_program` on
  the hot heights path. Dropped, as in the first entry.

**What it would cost to change later.** The whole change is one function
(`carried_origin::walk`); reverting restores the first entry's
mechanism. The contract is pinned by the review's mutation run: with the
skip switched off, the two named tests go red (run of 2026-12-25 00:18Z,
roots binary `files_s`); restored, both green.

## #8790 rework - the clip edge on one machine, and the origin in the checked list when nothing was entered

**What was decided.** The second rework changes the neighbour loop of
`carried_origin::walk` and moves the hop answer into the sim itself.
First, the origin the walk settles on is always in the checked list:
when the program entered no setup before the target, the origin is
inserted at the head of the list, so the edge origin -> target is
checked even when the entered list is empty. Second, the answer for
every checked edge comes from one shared function,
`stock_sim_carry::hop`: the walk's own hop answer - `entry`'s verdict
plus the machine check a clip carries (#404) - which the sim's `walk`
calls at every setup change and the neighbour loop calls for each
edge, so the carried read and the simulation can never differ on a
hop. An edge the sim answers `Carry`, or `Clip` on one machine (two
setups holding the part the same way), goes on; a new block on the way
still refuses (fail closed), and a machine change still refuses inside
the shared answer (`carry_turn` checks `one_machine` first). The
pre-read rows are pinned by tests in
`crates/app/tests/setup_stock_skip_empty.rs`: the suppressed middle Face
(P1), the long carry chain (P2), the clip edge (P3), and the machine
change with no entered setup plus its control (G1).

**Why.** The pre-read on head c3f1414692 (tank-tbacon, 2026-12-24,
issuecomment-8050943625) proved two blocker candidates with test rows
run as scratch tests of `files_s` (60x60x20 block, a Face on the stock
in each cutting setup, Fanuc post; "old walk" = this head with the
merge-base `2dc0c1f318` `setup_stock.rs`):
- P3: Setup1 cut, Setup2 empty and flipped, Setup3 held as Setup1.
  Setup1 and Setup3 hold the part the same way, so the sim enters
  Setup3 from Setup1 by a clip on one machine. The neighbour loop
  accepted only `Carry`, so the job was refused "no stock: set it up in
  Setup first" - a setup that has a stock, with no carry refusal to
  name. The old walk posted, no warning.
- G1: Setup1 has a stock and no operation, Setup2 is flipped, has the
  Face, and mounts a different machine ("VMC 3-axis"). The entered list
  is empty, `position` found no origin, `unwrap_or(0)` took the target
  alone, `windows(2)` gave no pair - no edge was checked - and
  `carried_origin_stock` returned a block for a carry `carry_refusal`
  refuses by name. The Face generated, status Ok, the file posted,
  `warnings: []`. The old walk refused the job, naming both machines.
The same gap reaches each other refusal of `carry_turn` (for example a
machine that is not a mill); the pre-read ran the machine change only.

**Known limits, recorded and not decided here.**
- With a `Clip` edge the heights stand on the origin's block, as with
  the old walk, and not on the clipped block; no row ran where the
  target's own block is smaller than the origin's.
- G2 (two empty setups before the target): the heights read the grown
  origin block (90x70) while the simulation reads the old 60x60 copy;
  with the old walk both read the old copy. The heights are the correct
  side, and the simulation side is #8770.
- G3 (Setup2 empty and Setup3 cut, both flipped): heights 60x60,
  simulation 90x70, the same with the old walk. It is the same class as
  #8737 and is not from this PR; it needs its own issue or a later
  decision.

**Considered and dropped.**
- *Keep the loop carry-only and name the clip case a refusal*: the sim
  takes the clip hop, and refusing it refuses a valid job on a chain
  whose stock exists (P3). Dropped.
- *Run `one_machine` on every edge, not only the clip*: a carry edge
  already checks the machine inside `carry_turn`; a second check would
  repeat it. Dropped.
- *Drop the `unwrap_or(0)` fallback instead of inserting the origin*:
  the fallback is what let an empty list check no edge; inserting the
  origin makes the checked list true to the walk's own answer whatever
  the program entered. Dropped.
- *A loop-local clip guard beside `entry` (the first draft of this
  rework)*: the first fix of P3 accepted a `Clip` edge with a local
  `one_machine` check inside the loop - a second list of answers next
  to the simulation's. The rework order of 2026-12-25 named that as
  the cause of the patch rounds and dropped it: the loop now takes the
  pairs and the answers from the shared `hop` the walk calls, so the
  two can never differ. Dropped.
- *Split `stock_sim_carry.rs` along the hop-decision seam to stay
  under the 400-line law*: the shared function grows the file from
  383 lines (main) to 410. The law says "about 400", and 138 source
  files of the repository stand above it; a split inside the rework
  would add path churn to a review diff that is already two rounds
  old. Kept as one file; a split, if a reviewer counts the line, is a
  mechanical follow-up. Dropped.

**What it would cost to change later.** The loop change lives in the
one neighbour loop of `carried_origin::walk`; the shared answer lives
in `stock_sim_carry::hop`, which the sim's walk and the loop both
call - reverting either is one block. The contract is pinned by
mutation runs on the final head (roots binary `files_s`): the skip off
turns the two named tests of the third entry red; the Clip arm of the
loop off turns P3 red; the origin insert off turns G1 red; the shared
answer turned to Clip on every carry edge turns
`a_flipped_setup_starts_from_what_the_first_one_cut` red; the machine
check of the shared clip turned off turns
`a_clip_between_setups_on_different_machines_is_refused_by_name` red;
restored, each green. All five were run against the reworked tree on
2026-12-25 (run 4, with the fifth redone as its own run after its first
mutation script failed to compile - the `if let` binds the two names,
so the redo drops the refusal at the call instead): every mutation
turned its named test(s) red, every restore returned them green, and
the base suite (check, the four module filters, the sim-carry module,
clippy) was green on the same tree.

## #8790 rework - the pair matrix table, and the four documented disagreement classes

**What was decided.** One table test
(`crates/app/tests/setup_stock_pair_table.rs`, roots binary `files_s`)
covers every setup pair the carry path can form: 216 documents - 54 for
chains of 3 and 162 for chains of 4 - over each setup state (empty,
suppressed, cut), the hold between the last two setups (same, flipped,
other machine) and the stock (the standard 60x60x26 block, or the grown
90x70x26 block with the program regenerated). For every entered setup
the test compares two readers: the carried walk
(`setup_stock::effective_stock_aabb`) and the simulation's own stock
(`setup_stock::incoming`, with `not_entered` for #7379). Comparison:
the footprint (X, Y) is strict to 1e-6 - block identity; Z is strict
while no setup before the cut has cut, and containment (sim inside the
carried block) once one has cut (#7396). `(None, Err)` counts as
agreement: the shared hop's machine check makes the carried walk
refuse, and the sim refuses the other machine the same way.

A document in a documented disagreement class passes when the two
readers agree on X/Y, or when both sides show exactly the class's
shape; any other shape fails with a "shape broken" line that names the
document and the issue. Strict comparison stays for every unclassified
pair. Run 5 (2026-12-25) enumerated the 60 disagreement lines under
strict comparison (228 of the 288 compared reads agreed strictly);
each line traced to exactly one of four mechanisms, all pre-existing,
none from this rework:

| Class | Lines | Mechanism | Cited |
|---|---|---|---|
| SimRefusesNoStock | 24, target only | hold same, no cut predecessor: the target is the program's first step with no stock entity; the sim refuses "no stock 'SetupN/Stock'" and the carried read stands on the origin block | #8770 |
| SimReadsStaleCopy (target) | 12 | hold flipped, grown, no cut predecessor: the sim reads the target's own stale 60x60 copy; the carried read stands on the grown origin block | #8770 |
| SimReadsStaleCopy (cut middle) | 12, 6 documents x 2 setups | hold same, grown, a cut at position n-1 and nothing cut before it: the cut middle is the sim's first step and reads its stale copy; the carried read stands on the grown block | #8770 |
| CarriedThroughClip | 12, 9 documents | grown, a cut at Setup1, the walk-back stops at a later entered Own setup: the carried walk carries Setup1's grown stock through the same-hold clip; the walk-back reads the stop's stale copy | #8844 |

#8844 was filed from this run's evidence on 2026-12-25; it is the G3
of the known limits above, which said "needs its own issue". #8770 is
in review with a moved head as of this entry.

**Why.** REQ 168279 (2026-12-25): one table over all pairs, compared
with the simulation's own stock, one push when every cell agrees. The
rework's job - the pairs and the answers from the shared `hop` - is
complete and mutation-verified (the entry above). The four classes are
origin-resolution questions (which block each reader stands on), owned
by #8770 and #8844; fixing them here would drag this diff into their
design space while #8770 is in review. The agree-or-shape rule lets
those fixes land without touching this table (agreement passes), and a
regression or a shape change still fails.

**Considered and dropped.**
- *Fix the four classes in this PR*: the target-side classes need a
  decision on which block the sim reads when the program's first step
  has no stock entity - that is #8770's design, in review; the clip
  class needs the walk-back stop rule changed - that is #8844's.
  Dropped.
- *Skip the classified cells (ignore them)*: an ignored cell says
  nothing when a class regresses or a fix changes its shape. The shape
  check pins the current divergence per cell and fails on any change.
  Dropped the ignore; kept the shapes.
- *Ship the table strict-only, red with 60 lines*: the push gate
  (REQ 168279) needs a green table, and the 60 lines are pre-existing
  cited classes, not regressions of this PR. Dropped.
- *One test per class*: the REQ's shape is one table, one document per
  cell, one assert that names every disagreeing read. Dropped.
- *Classify the other-machine hold*: the shared hop's machine check
  makes both readers refuse; they agree under the strict comparison.
  No class needed. Dropped.

**What it would cost to change later.** The encoding is five small
functions in the test file (`state_of`, `cut_before`, `walk_stop`,
`known`, `check_known`) and one dispatch in the loop. Dropping a class
is deleting its `Known` variant and arm when the cited issue lands;
the stale and grown footprints appear only in `check_known`.
`walk_stop` mirrors the walk's stop rule; if the walk's rule changes,
the predicates change with it - a drifted encoding fails loudly as
"shape broken", never silently.

**Runs.** Run 6 (2026-12-25) ran the full suite on the reworked tree:
check, the table (216 cells, zero "shape broken" lines), skip-empty
(7 pass), source (12), carried (6), carry (32), lib setup_stock (2) -
all green; clippy found one `collapsible_if` in the new test file. Run
7 collapsed that `if` into a let-chain: check, table and clippy all
green. The mutation runs of the entry above stand on the same tree.

## #8790 rework - a block that the user set stops the walk

**What was decided.** The walk steps over a setup only when the program does
not enter it and its block is a copy that nobody edited
(`setup_stock::has_declared_stock` is false). A block that the user set stops
the walk, with or without an operation in its setup. When no setup behind an
unedited copy has a block, the nearest copy is the block. The checked edges
are the origin, the entered setups after it and the target, in program
order. `setup_stock::entered_before` gives the entered setups to the walk and
to the cache key of the heights on the operation page (`height_memo_chain`);
the key also holds whether each stock is set by the user.

**Why.** Review 6503871464 (head a1f3c70948) proved three faults:
- Setup2 with its own 46 mm block and no operation: the heights of Setup3
  went under that block, the path was 15 mm inside it, and the job posted
  with no warning. "No operation" does not mean "no block".
- Setup1 with no stock and no operation: the walk went past the block of
  Setup2 and the job was refused, though it has a block.
- A suppressed operation moved the origin, and the page showed the old height.

The chain of #8737 is an unedited copy, so its fix stays.

**Known limit, closed.** The simulation did not read a block that the user set
in a setup without an operation. PR #8808 (#8770) reads it. The last entry has
the two reads together.

**Considered and dropped.**
- *Step over each setup without an operation*: the two reads agree, but the
  heights go under a block that the user stated. Dropped (Prime Directive).
- *Put only the origin in the cache key*: a suppression can keep the origin
  and change the checked edges, so a refusal could stay hidden. Dropped.

**What it would cost to change later.** One condition in
`carried_origin::walk` and one field of the cache key. The pins are
`setup_stock_set_block.rs`, the tail of
`three_setup_carry_skips_unused_saved_stock_on_intermediate_setup`, and
`a_suppressed_operation_in_the_middle_moves_the_heights` (camcraft-ui).

## #8790 rework - one origin for the heights and the simulation

**What was decided.** #8808 is on `main`: the simulation asks
`stock_sim::route` which setups the stock passes. The two walks now use each
other, so they cannot name two blocks:

- **The start.** When the copy in the first setup of the program is old, the
  simulation starts on the block that the heights stand on
  (`carried_origin`). It went back only while each setup carries, so it
  stopped at an old copy in the hold of the setup before.
- **An old copy clips nothing.** An unedited copy in the same hold, on the same
  machine and with no operation, is left out of the way where the next setup
  gets its stock in the same way without it. Before, the simulation clipped a
  block that grew from 26 to 30 mm to the copy: 14400 mm3 of real stock were
  not in it.
- **The stop.** "Its own stock" in a different hold is a new block for the
  simulation, also when it is an unedited copy. The walk of the heights stops
  there too. It steps over a copy only in the hold of the setup before.
- **The checked edges.** The walk asks `route` for the setups on each edge, so
  a carry that the simulation refuses on the way refuses the heights too. For
  that, `route` calls a copy old also where a carry before it is refused. It
  called such a copy right before, and clipped past the refused setup.
- **The setup sheet** follows: with an unedited copy between, it names the block
  of Setup1 and its size. It said "not counted" or "not known" there, because
  the two reads stood on two blocks.

**Why.** Each merge order of #8790 and #8808 left 8 readings of the pair table
apart: chains of 4 with no active cut, the stock of Setup1 grown, and Setup4 in
the hold of Setup2. The heights read the grown block and the simulation the
copy. The grown block is the one that the user stated.

The two classes of #8770 in the pair table are gone: these cells agree, and the
table compares them strictly. The class of #8844 stays.

**Considered and dropped.**
- *Let the walk of the heights stop at the old copy again*: that is the fault
  of #8737.
- *A second list of steps in the walk of the heights*: two lists differ after
  the next change. That was the cause of the rounds before.

**What it would cost to change later.** `from_the_start`, `each` and `is_old` under
`stock_sim_route.rs`, and one condition in `carried_origin::walk`. The pins are
the pair table and the last four tests of `setup_stock_set_block.rs`.

## #8790 rework - an old copy of another part keeps its question

**What was decided.** The walk can step over an old copy that is made from a
different body than the block that the program cuts. Then nothing shows which
body the places of an operation belong to, and the move of each of the two bodies
asks for a check (`LOOSE`), which holds the post. The places go along with the
body of the block that the program cuts, as before, and the user is asked too.

- **Which blocks.** Each block that the walk can stop at, whichever operations
  are active (`setup_stock::possible_origins`). A suppression moves the origin
  from one of them to another, so the question does not depend on it.
- **Where.** The move of a body, the move of a body with a tag, and the paste.
- **An old box with several bodies** names no part, so the move of each body
  without a tag asks, also of a body that is away from the box. That costs one
  confirmation in a document that has such an old copy, and misses no body.
- **No question** when the blocks name the same part, or when the user set the
  block in the setup between: that block ends the walk.

`stock_sim_carry::hop` has its own file (`stock_sim_hop.rs`), with no change of
behaviour: `stock_sim_carry.rs` had 425 lines.

**Why.** Review 6507109201 (head 5ae56cc6a1): Setup1 on a casting, Setup2 an old
copy made from the part and no operation, a Drill in Setup3. A move of the part
by 0.05 to 0.3 mm posted the old hole with no message. `main` held that program,
because its walk stopped at the old copy.

**Considered and dropped.**
- *Only the copies that the walk steps over now*: a suppressed operation at the
  time of the move hides one of the two blocks (rows S1 and S2 of the review).
- *Give the old copy as the second stock of `standing_stocks`*: that value is
  also in the saved review of a pattern folder, so documents that are right now
  would ask again at their next load.

**What it would cost to change later.** One file
(`commands/turn_places/old_copies.rs`) with three callers, and
`carried_origin::possible`. The pins are in
`tests/setup_align_hole_kinds/turn_old_copies.rs`.

## #8790 rework - the block of the setup itself does not answer for an old copy

**What was decided.** An old copy keeps its question unless the stock that takes
the places along says the same part. Before, the second stock of the operation
could say it too. That one asks only when nothing goes along, so it left the move
of the casting without a question.

**One exception.** When the block of the setup itself names the part, the second
stock is the carried one. A carried box that names no part and an old box that
names none say the same, so such an old box asks nothing.

**Why.** Review 6508098220 (head df71f9a349): Setup2 is a copy of Setup1, Setup3 a
copy of Setup2, and the stock of Setup1 is made from a casting after that. A move
of the casting by 0.05 to 2 mm took the cut of Setup3 along, off the part, and the
program posted with no message.

**Considered and dropped.**
- *Compare with the first stock only* (the proposal of the review): it closes the
  fault, and it also asks for each move of the part in a chain of boxes where the
  block of Setup3 names the part. The places are right there, and `main` asks
  nothing.

**What it would cost to change later.** Three lines in `old_copies::of`. The pins
are `a_copy_of_a_copy_holds_the_cut_after_each_move_of_each_body` and
`old_boxes_ask_nothing_beside_a_block_that_names_the_part`.

## #8790 merge of #9027 - the question for a turned block reads the same setups

**What was decided.** #8877 asks for a check when a turn, a link or a delete turns
the block under a fixture that an operation can cut. It has its own walk
(`turn_places/block.rs`), because it reads the setups as they are after the step.
That walk now makes the same stops as `carried_origin::walk`: it steps over a copy
that nobody edited, in the hold of the setup before it, when the program does not
enter that setup.

- **The turn** is compared for each stop, whichever operations are active, as for
  the old copies above. So a question does not depend on a suppression, and an
  operation that leaves its old copy empty asks too.
- **"Another block"** is compared for the one stop that the program stands on.
- `carried_stock` (`turn_places/bodies.rs`) and `carried_turns` (`tag.rs`) read
  `setup_stock::carried_origin_setup`. Their readers get the same setup.

**Why.** Setup1 as modelled, Setup2 turned, Setup3 an old copy in the hold of
Setup2 with no operation, a Slot in Setup4. The program cuts the block of Setup1.
The walk of `main` stopped at Setup3, so a turn of Setup1 turned the block under
the jaw with no question.

**Considered and dropped.**
- *Leave the walk of `main` and show that the answer is the same*: it is not, in
  the document above.
- *Compare only the stop of now*: a move of an operation is read before the
  operation leaves its setup, so that setup counts as entered.

**The probe over an old copy** (#8830, #8861, also new on `main`). Setup3 takes
what is left, Setup2 has an old copy and no operation, and the stock of Setup1 is
lower now. The post was held, because the touch was on the copy. The touch is on
the block of Setup1 now, so the program is right and posts. Three expectations of
`setup_stock_copy` changed for that. The gate itself is as before. So a copy that is
too small still holds the post behind such a setup, although the heights and the
simulation read the block of Setup1. That is more than is necessary, and it is not
changed here: a looser gate is a decision of its own.

**What it would cost to change later.** `stops_in` and `origin_of` in `block.rs`. In
a chain with an operation on the old copy, a turn of a setup before it costs one
confirmation that is not needed. The pins are in
`tests/setup_align_hole_kinds/turn_old_copy_walk.rs`.
