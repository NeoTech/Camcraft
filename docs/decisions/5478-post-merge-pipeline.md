## #5478 - Post-merge hold becomes a parallel pipeline

**The order.** The maintainer gave the order on 2026-12-04, on #681: the
merger merges the next PR while an earlier post-merge run is in progress,
when a post-merge runner is free, so the runners test in parallel. A red
run stops all merges. The red main hold stays.

**What was decided.**

- **Post-merge hold** has three checks before each merge on `main`,
  inside a batch and between batches. The read is `gh run list --workflow
  post-merge.yml --branch main --event push --limit 50`; a
  `workflow_dispatch` run or a run of a different branch does not count.
  1. **No run holds.** Go down the list from the newest run and stop at
     the first `success` run. Each finished run above it that is not
     `success` holds (`failure`, `cancelled`, `timed_out`,
     `startup_failure`, each other conclusion). With no `success` run in
     the list, read more; with none at all, no merge.
  2. **A free runner.** The count of runs that are not `completed` is lower
     than the count of online runners with the label
     `camcraft-post-merge`. When the runner read fails, the count is 1.
  3. **The head is listed.** A run of the head of `origin/main` is in the
     list, so the next merge waits until the run of the last merge exists.
- A run that holds ends when a run of the same commit or of a later commit
  of `main` is green. This is the end that **Runner fault re-run** already
  gives a red main. The green run of the fix commit is such a run.
- A run that holds with `failure` is a red main, except a runner stop of
  **Runner stops**. A runner stop and each other conclusion are not a red
  main, but they hold all the same.
- A red run names its own `headSha`, not the newest head of `main`.
- The fix of a red main does not wait for a free runner or for a listed
  run. After it merges, `main` stays closed until its run is green.
- The `PROCESS_VERSION` PR of a batch still does not count in the four,
  and it does not wait for a free runner.
- **Maintainer bulk merge** lifts the free-runner check and the wait for a
  listed run. It does not lift a run that holds.
- The `merge-ready` skill cites the rule and keeps only the commands.

**Why.**

- With one wait for the green head, one post-merge runner sits idle while
  the other runs, and a batch of four makes three runs of intermediate
  commits before the run of the newest head. The order asks for the
  runners to work in parallel.
- The first draft read only `failure` as a hold, counted 2 runners when
  the read failed, and did not wait for the run of the last merge. Each
  of these was looser than the old rule (review of `15fc865e3`). This
  version keeps the old strictness at each of those points, so that the
  free-runner check is the one change.
- "Stop at the first green run" gives each failed run a clear end, also
  with no fix commit (a flake), and it cannot forget a failed run: each
  run above the newest green run is read, however old it is. A green run
  of a later commit tests that commit's tree, which holds each earlier
  commit, so the end matches **Runner fault re-run**.

**Dropped.**

- A wait until the current head of `main` is green before the next merge
  or the next batch: dropped. The order is to merge when a runner is free.
- A merge with no runner check: dropped. That queues runs and does not
  match "when a runner is free".
- Only `failure` holds: dropped. A cancelled or timed-out run leaves its
  commit untested, and the old rule held on it.
- A runner count of 2 when the read fails: dropped. An unknown count
  must not assume free capacity. With 1, the merger merges only when no
  run is in progress, which is the old wait. Fact of 2026-12-04: the
  runner read (`actions/runners`) gives HTTP 403 to an account without
  admin rights on the repository. Such a merger thus gets the old wait,
  and the parallel merges need a merger whose token can read the runners.
- A fixed window of 20 runs: dropped. An old failure could leave the
  window and be forgotten.
- A change to `.github/workflows/post-merge.yml`: dropped. It already
  starts one run for each push and does not cancel a run. The process
  rule was what serialized the merger. A `.github/` change is the
  maintainer's merge.

**Not loosened.** The red main hold. The batch cap of four. A safety PR
merges alone. A breaking PR merges alone. **Post-merge cancel**. A
cancelled, timed-out or stopped run holds as before. An unknown runner
count gives the old wait. The fix of a red main does not wait, and `main`
stays closed until that fix run is green. A side branch still uses the
local batch gate after a sync. The free-runner wait inside a batch is
stricter, not a loosen.

**Cost to change later.** The rule **Post-merge hold** in
`docs/process/merge.md`, the sentences that cite it in **Red main hold**,
**Merge batches are small**, **Post-merge cancel** and **Maintainer bulk
merge**, the `merge-ready` skill, one sentence each in the coordinator,
the `gate`, `coor` and `runners` skills, and the oversight tick in
`docs/process/roles.md`.
