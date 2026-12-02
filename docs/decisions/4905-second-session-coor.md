## #4905 - The second-session skill uses coor

**Decided.**

- `coor` carries the messages and the leases between the main session and a second session.
- The setup and each approval are a comment on the open issue `Second session setup`. A message only points to it.
- The review lease of `coor` is added to the ownership guard. It does not replace the guard.
- Without `coor`, the skill uses `SendMessage` for a local session, or comments on the setup issue.

**Why.**

- The maintainer asked for the use of `coor`.
- A channel message has no authority. A handoff by message alone cannot carry an approval.
- `coor` also reaches agents of other tools and other machines.

**Dropped.**

- The brief with all approvals in one message. The receiver cannot trust it.
- The `coor` lease in place of the repository locks. AGENTS.md stays the rule.
- A copy of the `coor` skill in this change. `coor skill install` writes it.

**Cost to change later.** One skill file.

**The `coor` skill is in the repository.** The maintainer asked for it on 2026-11-30 ("Add the coor skill to this change"). The file is the output of `coor skill install`, with no change by hand. `AGENTS.md` gets one row in the skill table. To update the skill, install it again.
