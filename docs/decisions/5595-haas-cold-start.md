## #5595 - Haas coldStart and toolChangeXY: the unit of the place, and Z up before G49

Review fixes on PR #5646.

### toolChangeXY is read in program units and written as stated

**Decided:** the two numbers of `toolChangeXY` are in the program's unit
(`postOptions.Units`), as the option's description says. The post writes
them as stated, at the unit's decimals (three in mm, four in inch), through
`fpu()`. They never pass through `fu()`, which reads millimetres.

**Why:** the operator reads the place on the control's machine position
page, in the unit of the program. Before the fix an inch program posted
`toolChangeXY: "-10 -2"` as `G53 G0 X-0.3937 Y-0.0787`.

**Dropped:** to convert the numbers to millimetres at the option boundary
and to write them with `fu()`. The two conversions do not round-trip at
four decimals for each value, and the word must be the number that the
operator typed.

**Cost to change:** a different unit contract (always millimetres) changes
the description and `fpu()` at one place, and each inch user's stored
option.

### Z goes up before the G49 of a cold start and of a parked tool change

**Decided:** `liftBeforeG49()` writes `G90 G53 G0 Z<safe Z>` before the
safe-start block (`G17 G90 G94 G54 G40 G49 G80`):

- under `coldStart`, at each operation, the first operation too. The lift
  is the operation's N block, so a run that starts at that N makes it;
- with `toolChangeXY` alone, at each tool change after the first section.

With the two options off the post writes no new block.

**Why:** the posts' law "Z goes up before a later tool change's G49"
(`assets/posts/AGENTS.md`, #4341): a control of the Fanuc family can move Z
on a `G49` block with no axis word. The lift is made while the length
offset is still active.

**Choices inside it:**

- `G90` is on the lift block. G53 is a word of absolute mode, and a run
  that starts at the N has not read the safe start's `G90` yet.
- The N stands on the lift, and the whole safe start is the block after
  it. The test `every_operation_starts_cold_at_its_own_n_...` pinned the
  safe start on the N block; it now pins the lift on the N block and the
  whole safe start on the next block.
- `coldStart` on a machine that states no safe Z retract is refused by
  name (a thrown error). Before, such a program posted with no lift.
- `toolChangePlace()` keeps its own `G53 G0 Z` before the `G53 G0 X Y`.
  After the new lift this block moves nothing. It stays because the first
  tool change without `coldStart` has no other lift, and the X Y move is
  then never written without the Z block directly before it.

**Dropped:**

- One block `G53 G49 G0 Z` (the form of `retractHome`): the review asks
  for the lift before the G49.
- `retractHome(false)` as the lift (G28 by default): the other lifts of
  these two options and of the trunnion index are `G53 G0 Z` to the
  machine's stated safe Z.
- A lift only when no Go home or setup-change stop came before: a run that
  starts at the N has not made that earlier lift.

**Cost to change:** the order is in `startPreamble()` at one call; the pins
are in `crates/post/tests/script_rotary/cold_start.rs`.

### coldStart and a touch probe left on: off before the N, armed again in each operation

Takeover of PR #5646, after the merge of the refreshed #5629 (`probeArmedMoves`, `probeLinkSections`). It closes the
review's SHOULD-FIX "an armed probe can take the coldStart N before the lift".

**Decided:**

- Under `coldStart`, the operation's N is forced after the probe off block of the last operation, not at the top of
  `startPreamble()`. The probe off block is the last operation's tail. The N stands on the lift, as before.
- Under `coldStart`, no probe stays on into the next operation (`cont` is false). Each operation switches its own probe
  on (`probeOn`) before its first `G31`, also an operation that runs on with the probe and has no TOOL record.

**Why:** a run can start at any operation's N after a reset, with the probe off. If the post took the probe as still on,
that operation's `G31 ... M78` moves would run with the probe off, and nothing would stop a crash.

**Dropped:**

- To refuse `coldStart` with `probeArmedMoves` (as with `probeLinkSections`): the two can work together when each
  operation arms its own probe.
- To keep the probe on and write `probeOn` again after the N: the probe off and on pair would then stand on either side
  of the N, and the tail of the last operation would leave the probe on.

**Cost to change:** two lines in `startPreamble()`; the pin is
`ab_probe_armed::cold_a_probe_left_on_goes_off_before_the_next_operations_n_and_each_operation_arms_its_own`.
