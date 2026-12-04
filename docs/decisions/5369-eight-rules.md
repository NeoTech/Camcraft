## #5369 - Eight process rules of 2026-12-03

**The order.** The maintainer read a table of eight proposed rules on
2026-12-03 and ordered: "write it". The coordinator gave the order to the
writer.

**Two later decisions.** On 2026-12-03 the maintainer recorded two
`Maintainer:` lines on PR #5374 for head `6fabcb9dd`:

- "Two per host and lane (Recommended)": the limit of issues in work is two
  in each lane for each host (**Two lanes, two issues each**).
- "Only maintainer can cancel gates on requests and deliberation": no agent
  cancels a post-merge run on its own decision (**Post-merge cancel**).

**What was decided.** Each rule has a bold name and one place:

| Rule | Place |
|---|---|
| **Audit order** | `docs/process/review.md`, under **Review audit** |
| **Audit marker** (`<!-- review-audit: <full head sha> -->`) | `docs/process/review.md`; the marker is in the fixed strings of `docs/process/issues.md` |
| **Runner fault re-run** | `docs/process/release.md`, under **Runner stops**; the runner check and the steps are in the `runners` skill |
| **Quick gate takeover** | `docs/process/merge.md`; merge loop condition 4 names it |
| **Waiting is idle** | `docs/process/roles.md` |
| **A hold stops new work only** | `docs/process/roles.md` |
| **Post-merge cancel** | `docs/process/merge.md`; **Runner stops** and the `runners` skill cite it |
| **Maintainer session duties** | `docs/process/roles.md` |
| **Two lanes, two issues each** (changed) | `docs/process/issues.md`; the coordinator agent file cites it |

The `merge-ready` skill cites four of these rules by name.

**Conflicts with existing rules: the stricter rule stays.**

- **A hold stops new work only** against the stop words of **Orders over
  coor**: a typed `HOLD` or `FREEZE` still stops the action that it names
  at once, also work in progress. The new rule covers the hold of an
  agent; it does not weaken a typed stop word.
- **Maintainer session duties** against the role table ("Main session ...
  Orchestrates nothing"): the idle reminder goes to the coordinator. The
  maintainer session picks no task and dispatches no agent. The next task
  of **Waiting is idle** comes from the coordinator.
- **Runner fault re-run** against **Runner stops** ("re-run one time"):
  the re-run on a different runner is that one re-run, not a second one.
  The **Red main hold** stays until a green run.
- **Post-merge cancel** against **Runner stops** ("a gate job with no
  output at 50 minutes ... cancel only that run"): for a post-merge run the
  agent now asks the maintainer. Other runs do not change.
- **Quick gate takeover**: the agent of a counted review of that head
  never runs the gate, so the review stays independent of the gate.

**Recommended options taken.**

- The host of an issue is the host of its claimant. The host label is that
  of the limit on local builds. No new claim format was made.
- The name **Two lanes, two issues each** stays: it is true for each host.
  The limit on local builds does not change.
- The rule name **Superseded post-merge runs** became **Post-merge
  cancel**, because the rule now covers each post-merge run.
- "Author not available" means no ACK to an `ORDER` after its one repeat
  (**Orders over coor**). No new time limit was made.
- The audit marker counts only from a collaborator, as the other markers.
- The re-run uses `gh run rerun`, so that its report updates the `main is
  red` issue. A `workflow_dispatch` with `ref` reports nothing to it.

**Dropped.** Rule 7 of the issue (the merger cancels an older run that a
newer run covers): the later decision replaces it. Each rule beyond the
eight of the table and the lane change.

**Not changed.** The built-in Pick order of `coor next` has `limit = 2` for
each lane for the whole channel. This PR does not change the broker or its
client.

**Cost to change later.** Text in five layers, two skills and one
agent file, and one xtask pin (`the_rules_of_5369_keep_their_safeguards`).
