## #4882 - Path-kernel contributor rules on main

**What was decided**

- Put the path-kernel-on-main workflow rule (**Path kernel on main**) in
  `docs/process/issues.md`, and put the setting-gated defect priority clause in
  **Priorities: `P1`..`P9`, lower is picked first.** in the same file.
- Keep **Side branch** in `docs/process/issues.md` for non-kernel side branches
  and for retiring `side/path-kernel`, while stating explicitly that **Side
  branch** does not apply to path-kernel work.
- Update `.claude/skills/work-issue/SKILL.md` so path-kernel issues branch from
  `origin/main` and cite **Path kernel on main** instead of directing them to
  `origin/side/path-kernel`.

**Why**

- `AGENTS.md` is now the small core and `docs/process/issues.md` holds the
  issue and branch rules (**Process layers**, `PROCESS_VERSION` 180). Placing
  **Path kernel on main** there keeps each rule in one place and keeps all
  existing citations of **Side branch** valid while PR #5332 retires
  `side/path-kernel`.
- Separating the priority rule under **Priorities** avoids duplicating priority
  clauses across sections.

**Considered and dropped**

- Removing **Side branch** completely before `side/path-kernel` merges: dropped
  because `AGENTS.md`, `docs/process/merge.md`, `docs/process/pull-requests.md`,
  `.claude/skills/merge-ready/SKILL.md`, and open PR #5332 still reference
  **Side branch**.
- Duplicating the full rule text inside `.claude/skills/work-issue/SKILL.md`:
  dropped under **Process layers** (skills cite the bold rule name and do not
  copy rule text).

**Cost to change later**

- Small: docs/process and skill markdown only. Once PR #5332 merges and
  retires `side/path-kernel`, the closing `side/path-kernel` sentence in
  **Side branch** can be removed in a follow-up cleanup.
