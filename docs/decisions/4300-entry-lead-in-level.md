## #4300 - The kernel entry plans in its level

**Decided.** The entry stage of the path kernel plans an entry in its
level. `EntryPlanner::entry_in_level(first, region, cleared, choice,
level)` takes the same `link::Level` as the link stage: the cuts made, the
cuts planned, and the stay-down paths before the entry. The level drivers
(`motion::machining2d::kernel_level::plan_level`, the law kit `run` and
the K4 fixture driver) call it and add each lead to the paths of the
level, so a later link is proved clear of it.

- `EntryStage` plans each lead (the arc, the straight lead before it, and
  the straight lead of a hole or a column) clear of each move of the level:
  no proper crossing. A refused try keeps the reason `LEAD_CROSSES` in the
  notes of the entry (#4407).
- `EntryStage` adds the swath of the tool disc along each cut made and
  each path of the level to `cleared`. A disc that walks a cut at the depth
  of the level takes all the stock above that depth under it, so the swath
  is a cleared column. An entry after a lift inside closed rings (fig8,
  Outside) now comes down there and does not fly its lead across the rings.
- The provided form of `entry_in_level` plans with `entry` and refuses a
  crossing lead by name (`LEAD_CROSSES`). A planner that does not read the
  level is held to the law and never passes a crossing in silence.

**Why.** A crossing of two feeds at one depth is a verifier `Crossing`,
which blocks the post. The link proof read the cuts and the links, not the
leads; the entry read only its room. Both stages now read the same moves.

**Dropped.**
- A check in the link proof only (the issue's first case): it leaves the
  second case (a lead across the rings cut before it) open.
- A new argument on `EntryPlanner::entry`: it changes six stand-in
  planners and their callers for no gain. The provided method keeps them.
- The exit lead-out and the helix and ramp: they are not checked against
  the level yet. No case of the K4 or fig8 pins shows a crossing there.

**Cost to change.** The method is the one seam. A planner that reads the
level overrides it; the drivers do not change.
