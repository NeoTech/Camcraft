## #5611 - a contour tab's height counts from the stock's bottom under a through cut

**What was decided.** A 2D Contour tab is as thick in the stock as the Tab height says. Where Bottom Z stands under the stock's bottom, the Tab height counts from the stock's bottom, not from Bottom Z. `operation::tab_stock::under` gives the distance between the two bottoms, and the app adds it to the tab height that it hands to the contour kernel. The kernel's law is unchanged: it carries tabs below `bottom_z + tab_height` (#2579). The path carries a note with both bottoms and the tab's top. Where Bottom Z is at or above the stock's bottom, nothing changes and nothing is said.

**Why.** A plate is cut out with Bottom Z a little under its bottom, so that the cut goes through into the spoil board. Counted from Bottom Z, that break-through came out of the tab: Bottom Z 1 mm under the stock and a Tab height of 1.5 mm left 0.5 mm of tab in the plate, with no note. A thin tab can break, and the part then moves into the cutter. The Tab height is the user's statement of how much holds the part. Only the tab in the stock holds it.

**Considered and dropped.**
- A note only, with the height still counted from Bottom Z: it names the thin tab and leaves it thin. The report's risk stays.
- A stock bottom field in `ContourParams`, read by the kernel at each place that reads `bottom_z + tab_height` (four files): the same result, with every `ContourParams` literal in the tests changed. The app already knows the stock's bottom, so it states the height once.
- Counting from the part's own bottom: the part's bottom is not known for a selection of edges or a DXF sketch, and the tab holds the part to the stock.

**Not covered.**
- A tilted (3+2) contour: the stock's bottom along a tilted axis is not read here, as the other stock-bottom laws of `generate.rs` do not read it. The height counts from Bottom Z there, as before, and no note is given.
- A saved project: its cached path is the old one until the operation is generated again. A user who already added the break-through to the Tab height gets a thicker tab after that.

**Cost to change later.** One function, `crates/app/src/operation/tab_stock.rs`, and its call in the 2D Contour arm of `generate.rs`.
