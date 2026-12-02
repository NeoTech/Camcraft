## #4568 - Prepare guided setup before changing the document

**Decision:** Use the existing setup, machine, stock, and WCS rules to prepare
one command batch. Finish prepares the batch again against the live document.
The first setup points to the legacy stock and WCS. A user who chooses to
change their stock, origin, or machine must confirm the effect on any existing
unassigned operations. Operation assignments stay as they were.
For an XYZ-only edit, use the stored orientation as input and normalize
the resulting pose exactly as the Setup page does when it places an origin.
Undo restores the prior pose without normalizing it again.

**Why:** History grouping combines entries after they run. It cannot roll
back a refusal or restore discarded redo entries. Preparation can refuse
before any command runs. Explicit targets also keep the active setup from
redirecting a stock or WCS edit.

**Alternatives:** Sequential edits through the active setup can leave a
partially created setup. Creating private stock and WCS for the first setup
would change where existing operations resolve their stock and origin.
Adding datum transfer, stock carry, or picked origins later would require
preparation for those inputs and their dependencies.

**UI and screenshot plan:** Keep the regular creation action and its carry
option on Setups. Open Guided setup alongside it. Use the shared guide
navigation for Machine, Stock, Work origin, and Review.

Capture at 1280×720: the Setups entry points, Machine with a setup-only
choice, Stock with block fields, Work origin with XYZ fields, and Review
with the legacy-operation warning and disabled Finish. Then capture
Review with confirmation and the new setup after Finish. At 1024×640,
check that content can scroll while the focused step heading and
navigation remain visible. Use the structural tests for this change and
leave the committed PNGs for the release snapshot lane.
