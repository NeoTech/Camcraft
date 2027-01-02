## #10382 — Fanuc Lathe retracts home before a tool change

- **Date:** 2027-01-01
- **Decision:** In `assets/posts/fanuc-lathe.cps`, retract with `G28 U0` then `G28 W0` before indexing to a different tool (`lastTNo > 0 && tNo !== lastTNo && linesWritten() !== homedAt`), matching `haas-lathe.cps` and Fanuc's own `afterOp("home")`. Check `homedAt` before `opNotes()` so an `afterOp("home")` on the previous operation is not duplicated, and emit the retract after `(OPERATION: ...)` and before `G54` / `Txxxx`.
- **Why:** Prevents a turret index beside the bar and eliminates the diagonal `G00 X0. Z<R>` rapid through the bar when an axial drill follows an operation that ends beside the bar below `R`.
- **Dropped:** Refusing in the app by tracking the last endpoint across posts with no tool-change retract — retracting home before a tool change matches every other lathe post in the repository (`haas-lathe.cps`, Centroid CNC12, Sinumerik, Doosan, Tormach) and fixes the turret-index crash at the same time.
