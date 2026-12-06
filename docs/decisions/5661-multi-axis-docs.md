## #5661 - Check the multi-axis guide against current main

**Decided:** Check all seven multi-axis pages against the operation registry,
UI controls, machine files, post scripts and collision checks on current main.
Correct the guide's stale limitations, tool requirements, axis selection and
post support. Remove closed issue references from the reader instructions.

**Why:** The guide must describe the controls and refusals that users receive.
Rotary Flow, Haas rotary posting, explicit initial A0 indexing, standing-steel
checks and the supported A/B joint solver already ship. Multi-Axis Deburr
uses a chamfer tool and different tilt defaults from the ball-tool kinds.

**Considered and dropped:** Keeping the former "not implemented" statements
would contradict current code. Stacking on the open documentation PR would
conflict with the maintainer's instruction to start from main. The branch
starts from the fork's synced cut, then takes only the seven section pages
from current upstream main before applying these corrections. This preserves
recent guide changes without syncing the fork's product code between cuts.

**Cost to change later:** Update the affected guide passages and their existing
site checks when an operation, post or machine capability changes. All twelve
multi-axis operation kinds already have reference sections, so this check
needs no issue for an omitted operation page.
