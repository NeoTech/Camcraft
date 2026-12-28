## #8777 - "Probe work offset" where the earlier setups left no stock

**The cause.**
A column of a carried body has a top and a floor. Where a cut goes through, the floor is above the top. After a flip, the top of such a column is the old bottom face of the block: a finite height with no metal under it. The setup probe got the tops only, so it took that height.

**What was decided.**
- The setup probe reads the stock as `Touched` (`crates/sim/src/stock_sim/touch_top.rs`): the grid with its record of the cuts, and for each column whether stock stands there. A column with a film (`Body::FILM`, 0.02 mm) or less is air, as in `Body::holding_bounds`.
- When no column has stock, the probe is refused with "has no verified incoming carried stock". When only the center is cut through, it is refused with the message for the probe center.
- This holds on each way that the probe gets its stock: carried, carried with a pattern folder ahead, and its own block behind a clip.
- The X and Y of the touch do not change: the center of the carried box, cut-through columns included.
- The stamp of a setup probe gets the salt `setup-probe-on-cut-through-stock-8777` if a cut is ahead and the stock takes a turn between two setups. Such a probe reads Stale one time, because an old path can have the wrong height.

**Why.**
The probe states a height that the control uses as the work offset. A height where nothing stands is a wrong answer, so it is refused by name.

**What was considered and dropped.**
- `rest::carried_stock_body` gives nothing for an empty body, for all its readers. The laws of the rapids and the entries read the same grid, and there "more stock, never less" is the safe side. A column is read at its center only, so metal can stand between two empty columns. Those laws do not change.
- `Body::display_standing` as the grid of the probe: a write to a grid drops its record of the cuts. On a long stock the probe needs that record (#9432), and a legal job would stop.
- The center of the stock that stands as the X and Y of the touch: it moves the touch of jobs that are correct now.
- A salt only where a cut goes through: the stamp would have to run the simulation.

**Cost to change later.**
Low: one type in `camcraft-sim`, one caller, one salt.
