## #5684 - Cut from a split point: main keeps merging and testing while a release is cut

**Maintainer's decisions** (question dialog, 2026-12-05; the text of the
issue): (1) a cut names one commit of `main` and makes `release/vX.Y.0` from
it, and `main` keeps merging; (2) a cut fix goes to `main` first and is then
cherry-picked (`-x`) to the release branch, and the gate runs again; (3) the
gated commit changes only for a PR that corrects an error of the cut, and a
runner fault or an unreliable test is a new run of the same commit; (4)
`vX.Y.0` is on the gated tip of the release branch, and a second tag marks the
split point; (5) one runner cuts, the others serve `main`; (6) no cut freeze
and no post-merge skip for a cut; (7) after the tag the release branch goes
back to `main` through a normal PR with a merge commit.

**Decided unattended by the worker**, for the maintainer to confirm at the
merge:

- **Marker name `split/vX.Y.0`.** It does not match the tag filter of
  `release.yml` (`v[0-9]+.[0-9]+.0`) nor the `v*.*.0` list of `fork-sync`.
  Dropped: `vX.Y.0-split` (the `v*` patterns of tools read it as a version).
- **`cut.yml` stage `tag` makes the two tags**, in one atomic push. Dropped:
  the marker at the split, by hand: an abandoned cut would leave a tag that
  is never moved.
- **The split point is the merge base of the gated tip and `main`.** No new
  input and no state file. This needs a release branch without a merge from
  `main`, thus the rule and the check forbid one.
- **A script checks the release branch** (`cut-branch-check.sh`, in the gate
  stage and the tag stage): no merge commit after the split point, and each
  commit there is a release file commit or a `cherry-pick -x` of a commit of
  `main`. It holds decision 2 by a check, not only by text. Cost: a new kind
  of release file needs a line in the script. A hand-edited copy passes by its
  `-x` line, and the review of the release PR reads it.
- **The release PR is reviewed on the gated tip before the tag and merged
  after it.** The old order gave the review before the tag; it stays. Until
  the tag the PR has `held-for-merge`, and no agent refreshes it, also when it
  conflicts: a merge from `main` would move the split point.
- **The tag stage reads the head of the release PR, not its review.** The
  tag now comes before the merge, thus the merge conditions no longer stand
  before the tag. The stage refuses when no open PR of the release branch
  into `main` has the gated tip as its head (`pull-requests: read`). The
  counted review stays a rule of the text: the maintainer starts
  `stage=tag` by hand and reads it. Dropped: read the review marker in the
  workflow (it must also judge the account, the independence and an open
  change request). Cost to add later: one more step.
- **A copied fix is trusted by its `-x` line.** The content is not compared
  with its source (`git patch-id`): a legal copy with a hand edit differs
  too, and the review of the release PR reads each commit.
- **A correction of a release commit** (notes, changelog row, version,
  golden) has no copy on `main`. It is made on the release branch.
- **No refresh of the release PR before the tag; the next cut waits for the
  merge back.** Without it the next split would not have the version bump, the
  gathered decisions or the previous tag.
- **Merge back and decision files:** in a conflict the file of `main` stays,
  and a command in the skill compares each decision file that `main` added or
  changed after the split. A decision file that a copied fix brings stays a
  file until the next cut. Dropped: gather it again on the release branch (the
  merge back would keep the file of `main`, and the entry would be there two
  times).
- **A runner that runs a cut job is not a free runner** of the Post-merge
  hold. Without this the count would show a runner that cannot take a run.
- **Split point choice:** the skill recommends a commit with a green
  post-merge run. It is not a rule: a red `main` holds `main` only.

**Cost to change later:** low. Text, two workflows and two scripts. A tag that
exists is never moved.

**Not exercised:** no real cut. The gate and tag stages of `cut.yml` run only
at a cut. Not known before one: whether GitHub accepts the tag push of the
workflow token for a commit that is not on `main` when `main` changed a file
of `.github/workflows/` after the split point. The skill has the hand
fallback.
