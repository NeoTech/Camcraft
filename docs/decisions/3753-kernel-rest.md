## #3753 - Rest machining of the 2D Pocket on the path kernel (slice 2)

Slice 2 of the three slices in `docs/decisions/3753-rest-zigzag-pins.md`.
Sub-PR of `side/path-kernel`. With the switch at its default (`old`) the
output does not change: the old rest pocket runs, and its pins
(`rest_zigzag_pins`) stay green. Under `CAMCRAFT_PLANNER=new` a 2D Pocket
with rest machining from the entered previous tool runs on the kernel. It
was refused by name before.

**What was decided**

1. **The rest plan is the old one.** `rest2d::rest_plan` gives the rest
   area and the cutter-centre area. Its refusals and its status line note
   are in one function now (`checked_rest_plan`), which the two routes
   call. The old route's output does not change (the pins prove it).
2. **The rest area is one more input area of the ring set.** The kernel
   gets three areas (`kernel_rest::kernel_rest_areas`):
   - The cut area is the rest plan's centre area, grown by the tool radius
     and the stock to leave, inside the pocket. The region stage shrinks it
     by the same distance. Thus each tool centre is in the pocket's own
     centre area, and no pocket wall is cut.
   - The stock stands in the rest area. The load stage reads it.
   - The cleared area is the pocket (less the stock to leave) less the
     rest area. The entry stage uses it for a cleared column.
3. **The rings are `RingRef::Boundary`.** The rest areas are closed areas
   without a start side. The app arm adds `PASS_START_REST_NOTE` when the
   op has a pass start that is not Auto, as the old arm does.
4. **The entry.** A Plunge entry asks for an entry outside material. In a
   rest pocket the entry stage finds a cleared column. The converter makes
   each move down from the clearance height a plunge-feed move. Thus the
   trust in the entered previous tool is the same as on the old route: a
   wrong previous tool gives a heavier cut, never a rapid into stock.
   A lower level starts from over the stock top when its approach is not
   on a cut of the level above (the rule of #3752, item 7). That is a
   longer plunge-feed move in the cleared column, not a risk.
5. **The level loop is shared.** `kernel_pocket::kernel_plans_in` takes the
   cut area, the area where stock stands, and the cleared area.
   `pocket_kernel_plans` calls it with the pocket area and no cleared
   area, as before. `AreaStock` moved to `kernel_level` (the two recipes
   use it, and `kernel_pocket.rs` stays under 400 lines).
6. **Still refused by name under `new`.**
   - Rest machining from the previous operations
     (`KERNEL_REST_PREVIOUS_NOT_YET` in the app arm; the motion function
     refuses it too with `REST_NEEDS_STOCK`). It never falls back to the
     entered tool (#2033).
   - The Zigzag strategy (`KERNEL_POCKET_ZIGZAG`): slice 3.
   - The Adaptive strategy, "do not touch" areas (#3754) and the corner
     relief, as before.

**Why.** The issue asks for the rest area as an input of the shared ring
set. The kernel's region stage already makes a centre area from a cut
area, so the grown centre area is the smallest input that keeps the walls
safe without a new region kind.

**Dropped.**
- The rest area itself as the cut area: its erosion by the tool radius is
  empty in a narrow corner, and the tool would not reach the wall.
- The whole pocket as the cut area with the rest area as the stock only:
  the rings would cut air in the cleared middle.
- A new kernel region input for a ready centre area: a change of the
  kernel API for one caller.
- The old chain law of `rest_rings.rs` on the kernel route: the link
  stage of the kernel is the one chain law. `rest_rings.rs` stays for the
  old route until the switch-over.
- A proof of the cleared column for the entries of a lower level
  (`approach_proved` with the cleared area): it shortens a plunge-feed
  move only. A follow-up can add it.

**Readings** (70 x 50 pocket, 8 mm tool, 24 mm previous tool, two levels):
113 moves, 6 lifts, each with a named reason (the four corners are
separate areas). Each entry is a cleared column. No level has a gap.

**Cost to change later**: low. The three areas are one function, and the
level loop does not know about rest machining.
