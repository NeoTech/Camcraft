## #4444 - Live generation progress and a cancel that stops the worker (part 1 of 2)

**What was decided**

- The progress of one generation is a per-thread sink in
  `camcraft_motion::progress`, made like the #3035 cancel flag
  (`camcraft_motion::cancel`). The worker installs a shared `Progress`.
  Each cancel point counts one step. A generator with a known count of
  levels, lines, edges or runs announces it with `progress::expect(n)`.
  `run_job` announces its own two cancel points as the job's own steps
  (`progress::expect_job`), which give no percentage without a generator's
  count.
- The reading is a percentage when a count was announced, else a step
  count. The percentage never decreases (a high-water mark). An unfinished
  job shows at most 99 %. Only a result marks it complete (100 %); the UI
  shows 100 % only when the result lands.
- The GUI worker (`crates/ui/src/gen_worker.rs`) runs
  `StagedGeneration::finish_watched(cancel, progress)`. Cancel, and the
  abandon at a document change, set the job's cancel flag. The worker
  stops at its next cancel point and refuses with no path. Its late
  result goes to a dropped receiver; a later job has its own channel. The
  staging and `still_current` rules of #2257 are unchanged.
- A cancelled generation leaves the operation as it was before the
  Generate: no new path, no history entry, never a partial path. An
  operation that had no path keeps none ("never generated"). An operation
  that had a path keeps it with its own state word (OK or Stale). The
  status line says "generation of <op> cancelled - its old toolpath
  stays", as before.
- The UI shows the progress in the overlay text ("42 %" or "step 7"), as
  a filled bar when a percentage is known, and first on the operation
  page's status line ("Generating 42 % · ..." or "Waiting to generate ·
  ..."). The Jobs tab (#5503/#5504) reads `State::gen_progress`,
  `State::generation_progress_of(name)`, `State::generation_word(name)`
  and `GenProgress::{percent, steps, name}`.

**Why**

- A per-thread sink changes no generator signature, and a thread with no
  sink (CLI, MCP, tests) reports nowhere. This is the shape that the
  issue asks for: "the kernel has no UI dependency".
- A cancel point is already the coarse unit of work (one level, one
  line). Counting the same point keeps the cost to one thread-local read.
- Keeping the old path on cancel is the existing #2257 behaviour. The old
  path is the result of the operation's current inputs (or it shows
  Stale). Clearing it would destroy valid work, and it cannot be taken
  for the new result: no write happens.

**Dropped**

- A progress callback argument on every generator: it changes every
  signature, and the issue allows a value or a callback.
- Clearing the old toolpath on cancel: see above.
- A percentage for 2D jobs. The 2D generators have no cancel points and
  no step count of their own; `run_job` has two cancel points (before the
  job and after the rest simulation). Those two are counted as the job's
  own steps and give no percentage alone, so a 2D job shows no percentage
  and no step number: the overlay says "Generating <op> - 12 s" with the
  activity sweep, and the operation page says "Generating · ...". A bar
  that sat at 99 % for the whole generator run would read "nearly done"
  when it is not. A 3D generator that announces its count switches the
  reading to a percentage.
- A mid-run cancel of a 2D generator. Cancel stops a 2D generator only at
  `run_job`'s two checks: a cancel that comes after the second one cannot
  stop it. The job's result is dropped (the receiver is gone, so no path
  and no history entry), but the thread may still finish in the
  background. More cancel points in the 2D generators are a later change.

**What remains (the second PR of #4444)**

- Multi-threaded work inside one kernel operation, with the same output
  for each thread count, one shared and limited thread pool, and the
  browser build without threads.
- The equality test with 1 thread and with more threads, and the
  recorded times on the large fixtures.
- The cancel flag and the sink are per thread. Work that moves to pool
  threads must carry them into each task.

**Cost to change later**

- Small. The sink is one module. A callback form can wrap a `Progress`.
