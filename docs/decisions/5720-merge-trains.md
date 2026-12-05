## #5720 - merge trains: the open choices of the draft rule

The maintainer ordered a draft of the rule (issue #5720). He confirms it
and each looser item before the merge. Where the issue left a choice, the
draft takes the stricter reading.

### Train size

- Chosen: at most four source PRs in a level-1 train, and at most three
  level-1 trains in a final train (12 source PRs).
- Why: four is the batch size of **Merge batches are small**.
- Dropped: five in a level-1 train (15 source PRs, the example of the
  maintainer).

### Who does not ride

- Chosen: safety floor and safety diff, `P1`, breaking, outside, fork head,
  process file, `.github/`, `scripts/`, new dependency, `build.rs`, stacked,
  side branch, fix of a red main, and each PR that waits for the maintainer.
- Why: the issue excludes safety and breaking PRs. The others wait for the
  maintainer, or change the gate that tests the train.
- Dropped: to exclude only safety and breaking PRs.

### Review of the train PR

- Chosen: one counted review of the composition, by an agent that did not
  build the train, also when each merge is clean.
- Why: no merge to `main` goes without a counted review of its head.
- Dropped: no review for a clean train; a full second review of the code.

### Membership of a train

- Chosen: an ancestry check for each listed source head and level-1 train
  head, in the review and again before the merge. The issue lines of the
  body match the source PRs exactly.
- Why: a check that only refuses extra commits passes a train that omits a
  listed PR. Its `Fixes #N` line then closes an issue with no change on
  `main` (review of PR #5723).
- Dropped: the check in the review only.

### Conflicts and train branches

- Chosen: no hand resolution on a train branch, one push for each branch,
  and no stacked level-1 trains.
- Why: each commit of a train is then a reviewed commit or a clean merge.
- Dropped: a hand resolution with a delta review; a second train on the
  first (both are in the shape of the issue as options).

### `main` moves during a run

- Chosen: the head of `main` must be in the final train head. If not, the
  merger builds, runs and reviews a new final train. The merger merges no
  other PR from the start of the final run. This holds for a docs change
  too.
- Why: the tree that reaches `main` is then the tree that the run tested.
- Dropped: merge the train when GitHub shows `MERGEABLE`, and let the
  post-merge run test the result.

### Red train

- Chosen: no source PR of a red train merges until the merger names the
  cause. No re-run of a run with a `FAIL` row.
- Why: a PR that broke a train must not reach `main` by the normal path.
- Dropped: dissolve the train and merge its PRs in the normal way at once.

### Post-merge run of the train merge

- Chosen: no skip. The run is as for each other merge.
- Why: a skip needs a change in `.github/`, which is not in this change.
- Dropped: a skip by rule text only.

### Cut and red main

- Chosen: no train run and no train merge while `main` is red or while a
  cut is between its step 1 and its tag.
- Why: the post-merge workflow yields to a cut with a green result and no
  test. A red main needs the runners for its fix.
- Dropped: trains during a cut with only cut-list PRs.

### Cost of a later change

- Each choice is text in `docs/process/merge.md`. A looser choice needs a
  process pull request that the maintainer confirms.
