## #7882 - slice 2a: tab positions on the Contour page and in the viewport

**Chosen.**

- The Contour page's Passes group gets a **Tab positions** group: Pick tabs,
  one X and Y row and a remove button for each position, a typed add and a
  clear. A viewport click adds one position to the page draft. Apply or
  Generate commits it, as with the start and exit points of the same page.
- The page keeps the tab count equal to the number of positions, so the
  kernel's door (`contour_tab_at::door`) is never met by a page edit of the
  list. The Tab count row is a read-out while positions are stated.
- The first position replaces the evenly spaced tabs, and the status line
  says how many.
- Removing the last position leaves a tab count of 1, not 0. **Clear tab
  positions** keeps the count. An emptied list thus never cuts the part free
  without a word; the user can still type a count of 0.
- The click's own point is stored, not the nearest point of a wall. The
  kernel already projects it onto the nearest closed ring within its reach
  and refuses a point that is too far, so there is one law, not two.
- The pick refuses only what the kernel's door refuses whatever the geometry:
  a start point beside stated tabs, a tilted contour, more than 64 positions,
  a coordinate out of range. It then changes nothing.

**Why a draft, not one command for each click.** The sheet profiles' Pick
tabs (#5319) stores each click as a command and refuses while the page has
edits. On the Contour page the start and exit picks already ride the draft;
a second rule on the same page would surprise. One Apply is one undo step.

**Dropped.** A click on a position to remove it: the rows have a button, and
two tabs can stand close together. Numbers beside the viewport marks.

**Not in this slice.** DXF sketch sources, open runs, 'Do not touch' and a
start point beside stated tabs: each needs the kernel.

**Moved readings.** None: no planner, stamp, file or post code changes.

**Cost to change later.** Low: `crates/ui/src/contour_tab_pick.rs` and
`crates/ui/src/egui_app/op_page/contour_tabs.rs`.
