## #9183 - The Arc descents of a tool that does not cut on center: pins, no second repair

**Decided:** The generator does not change. The repair of #9133 (the Arc arm of `contour_bore` reads `stock_ceiling` in a column that no level opened) also holds the three rows of #9183. This change adds the pins that were absent: the three rows at motion level, and a job through the application with `center_cutting` off.

**Why:** The review of #9152 read a rest of up to 0.3 mm over one stepdown for such a tool, also with `material_top` stated. The inputs that the issue names do not show it with #9152 and #9128 together. The issue names no arc radius, sweep, transition or grid. Probes varied the arc radius, sweep limit, transition, climb, Blend turns, equal steps, tolerance, stock to leave and the angle of the pocket. With the stock stated as the application states it, no accepted path was more than 0.003 mm over one stepdown.

**The measure:** The part that is too deep is a thin sliver at the rim of the tool disc. A height map that samples points along the path can miss a cell there on one pass and cut it on a later one. It read 7.557 mm on a correct path at one grid, and 2.500 mm at the others. The new motion pin computes the cover of each cell exactly.

**Not part of this:** Stock higher than one stepdown is cut whole by the first level, at Top Z. The review of #9152 names it, and it is so on `main`. The probes compared such a path with the height of that stock.

**Not known:** Which input gave the rest in the review. If it is found, it is a new row for the pin, and possibly a repair.

**Considered and dropped:**

- One shared arc radius for all levels of such a tool, or the pre-steps of a centre-cutting tool without that condition: it changes correct paths, and no reading shows a need.

**Cost to change later:** Two tests. No code, stored field or stamp changes.
