## #3431 - Gate: long queued test steps run as shards of their `--list` names

**What was decided.** After the builds of a batch or release gate, each queued step that took 120 s or
more in the newest `timings.tsv` is split. The gate runs the step's own command with `--list`, and deals
the test names into steps named `<step name> [k/n]`. Each shard runs the same command with
`--exact <names>` and takes one queue lane. The code is in `xtask/src/shard.rs` (rules, no I/O) and
`xtask/src/shard_run.rs` (the list call and the log check).

**Why.** A 16-core run has 8 lanes of 2 test threads. One long binary held one lane while the other
lanes had no work. More `tests/*.rs` binaries cost 80-130 MB each, and the slow unit tests of
`camcraft-motion --lib` cannot move out of the library. A shard needs no new binary and no Gate map change.

**The choices.**

- **The list comes from the step's own command.** The command keeps its `--ignored` and `--skip` args,
  so the list is exactly what the step runs, macro-made tests included. A debug step of a crate with a
  recorded build starts the test executable (`direct`). Each other step starts cargo, as the step
  itself does. Dropped: a search of `target/` for the executable. `artifacts.rs` forbids it (a glob can
  start the GUI), and the release build of several packages records no executable.
- **Shard count:** the smallest of the test count, the lane count and `seconds / 30`. Few tests give
  one test in each shard. A step at the 120 s limit gets 4 shards, not 16: each shard has a start cost.
- **Names are dealt in turn**, in the listed order (by name). The tests of one slow module go to
  different shards. Dropped: a split by the time of each test. The gate has no time for each test.
- **16,000 characters of names for each shard.** The Windows `CreateProcessW` limit is 32,767
  characters. Half stays free for the path and the other args. The split adds shards until each one is
  under the limit.
- **Two checks, because `--exact` runs nothing for a name that libtest does not match.**
  1. Before the run: the shards must hold each listed name exactly one time (`shard::verify`). The list
     itself must agree with its own summary line (`N tests, M benchmarks`).
  2. After the run: the log of a green shard must have a result line for each of its names
     (`shard::unrun`). If not, the shard is a `FAIL`, and its log gets an `error:` line.
- **A step that cannot be listed or split runs whole.** A `note:` line says why. Dropped: a gate error.
  The whole step runs each test, so no coverage is lost, and a list fault must not stop a cut gate.
- **`timings.tsv` keeps one row for each shard.** `lanes::parse_timings` adds a row for the step: the
  sum of its shards. The step stays over the limit and is split again. The shards queue longest first
  by their own rows. A shard without a row (a new shard count) gets an even part of the step time.
- **`--failed` selects the whole step** from the log of a red shard (`shard::base_stem`). The plan has
  no shard when the selection runs. `--only "<step name>"` selects the whole step too.
- **The lane and wave verdicts count plan steps, not result rows** (`shard::whole_steps`). A step
  counts as run only when each of its `n` shards has a row. Without this, the 8 shard rows of one step
  read as 8 planned steps that ran: a stopped wave could read `PASS`, and a full lane could read red.
- **Never split:** `ISOLATED` targets and ui steps (they are not queued), known-fail steps, steps with a
  filter of their own, `--doc` and `--bins` steps, and each step when the budget gives one lane.
- **`CAMCRAFT_GATE_NO_SHARD=1`** runs each step whole, for a comparison run.
- **The printed command of a shard** shows the first name and the count of the others. The args that
  run are not changed.

**Dropped.** A new field on `plan::Step` for the names. The names are the args after `--exact`, and the
shard name marks the step. A shard of a shard is not possible: `--exact` makes a step not eligible.

**Not done here.** The `gate` skill has no paragraph on shards yet. The session could not edit
`.claude/skills/gate/SKILL.md`: the editor refused the file. The PR body has the text.

**Cost to change later.** The limits are three constants in `shard.rs`. The shard name format is read
in `shard::base_of` and `shard::base_stem` only.
