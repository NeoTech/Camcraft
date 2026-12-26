## #9149 - Trace and Engrave choose their levels from the stock that the earlier operations left

**Decided:** Trace and Engrave plan with the raw stock top, then read the stock again where that plan goes (`LevelStock::reread`, #6555), as 2D Contour, 2D Pocket, 2D Adaptive and Circular do. A Top Z on a faced top is then the top of the material and no level. A Top Z under stock that still stands stays the first level (#2004).

**Why:** With the raw stock top, `cut_levels_under` kept a level at Top Z after a Face had removed the stock over it. The outline was cut in air one time.

**Levels only:** The lowered top chooses the levels. The height where a sketch mark starts to feed down stays over the stock as declared (`links.approach.stock_top`), so no rapid goes lower than before.

**Considered and dropped:** Lower the start of the feed too. It saves a short feed in air, but it makes a rapid depend on the reread. That is a change of its own.

**Stamp:** No salt. A saved path with the level in air is safe; it loses that level when it is generated again.

**Cost to change later:** One arm of `generate`. No parameter, stored field or project format changes.
