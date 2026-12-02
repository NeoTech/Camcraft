## #4736 - Check open contours against the part

**Decision:** Apply the existing `clear_of_part` cutter-envelope check to the untouched centerline before accepting the no-side branch.

**Why:** An open contour can end at a wall even when no material side is selected. The check refuses that unsafe shelf run with the existing named wall refusal, while accepting centerlines that are truly clear.

**Considered and dropped:** Changing the material-side heuristic would alter side selection beyond this case. Adding a second clearance test would duplicate existing logic and could produce different refusal behavior.

**Change cost:** Reverting this later requires removing the check from the no-side branch and accepting the wall-ending path again. Changing the clearance policy requires updating the shared `clear_of_part` behavior and its callers.
