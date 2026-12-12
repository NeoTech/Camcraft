## #6112 - post-merge report jobs wait in a queue

Decided unattended by issue-worker-6112 (effort:medium).

- **Chosen:** `queue: max` on the concurrency group of the `report` job in `post-merge.yml`. GitHub's default
  (`queue: single`) keeps one waiting job and cancels it when a third one arrives. With `max`, up to 100 jobs
  wait, and they start in the order in which they began to wait. Source: GitHub's concurrency documentation and
  its changelog of 2026-05-07.
- **Unchanged:** one report at a time, and the skip of a commit older than the last reported one
  (`post-merge-report.sh`). The skip does not depend on the order of the queue.
- **Dropped:** a per-run group with a wait script in the job (the proposal on the issue). It needs
  `actions: read`, a new script, a time limit, and it holds a runner while it waits.
- **Verdict delay, accepted:** the `verdict` of an older run can wait while lanes of newer runs hold all
  runners. A workflow has no job priority. A verdict on a GitHub-hosted runner bills minutes, and a new runner
  label needs a runner. The delay is written in the header of `post-merge.yml`.
- **Not tested:** no run with three waiting reports. The pinning test reads the workflow text.
- **Cost to change later:** low. One line in the workflow and one assert.
