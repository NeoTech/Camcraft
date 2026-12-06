## #5657 - Check the getting-started guide against the shipped interface

**What was decided:** Correct the guide from the current command table, ribbon
plan and workspace requirements. Keep the example project names and program
excerpts unchanged. Name keyboard shortcuts with Ctrl and Cmd in separate columns.

**Why:** The guide still describes earlier import keys and ribbon groups. A new
user must be able to find the command that each instruction names. The workspace
now requires Rust 1.95. Graphics settings and theme preferences must also be
described at their current locations and with their actual history behavior.

**Considered and dropped:** Do not change application behavior to match old guide
text. Do not infer a feature from a machine-file spelling alone. Check the parser
and the visible machine-mode list before changing the stated support. Do not
replace project tool names with prose names that the project does not show.

**Audit completion:** Read all eight pages in the getting-started section. Correct
the three walkthroughs as well as the four interface pages. Keep the section index
unchanged because its links are correct. Use full tool types and explain each
choice near the tool instructions. Distinguish stock pictures from the refused
stock verdict for indexed and rotary programs. Remove issue references from the
walkthrough prose and retain the actual limits and unverified machine-run status.

**Overlap decision:** The maintainer decided on 2026-12-05 that this audit must
not stack on PR #5697 or wait for it. Continue the existing draft from its main
base and correct the references on these pages. The decision is recorded on
issue #5657, comment 7443215495. The alternative of stacking across forks was
dropped under that explicit decision.

**Coverage:** The new workflow tabs, command search, interface scale and box
selection fit the existing first-run and keyboard pages. No separate missing
page was identified in this section. The wider feature-coverage ledger is #5703.
The existing screenshot checklists remain pending images. Source checks do not
establish a native install, a PathPilot run or a physical machine run.

**Cost to change later:** Update the relevant guide page when a command, shortcut
or workflow tab changes. Keep the example projects and their documentation in
agreement when a walkthrough changes.
