## #7795 - V2 2D Pocket: conventional milling (first part)

**Decided.**

- Under `DEBUGGING V2 PATHS`, a 2D Pocket with conventional milling
  (`climb` off) is planned by V2. It was refused by name. Rest machining
  and corner relief stay refused by name; they are the rest of #7795.
- **Each ring and each finish lap runs the other way round** (clockwise on
  the outer wall: the material on the left of the travel, with M3). The
  old planner does the same: `waterline_passes` reverses each ring, and its
  finish ring is one of them.
- **The helix and its flat circle do not change.** The old planner's helix
  does not read `climb` either: both bore the opening the same way for
  either direction.
- **The recipe reads the cuts that are cut.** `PocketRecipe` has a new
  field `direction`. With conventional milling, the load reading and the
  finish stage read the rings reversed (each ring keeps its start point),
  and the finish runs `FinishInput::conventional` (the laps against the
  loop, each lead on the right, #7775). The new `PocketPlan::cuts` holds
  those cuts, and the adapter cuts them. A hop joins two closed rings at
  their start points, so the hops do not change (pinned). The guide is not
  changed: `Fill::Rings` keeps the rings as the guide made them. No shared
  stage changes; the adapter still proves its own links on the cuts.
- **The zigzag rows refuse conventional milling by name**
  (`RECIPE_ROWS_DIRECTION`): rows run both ways in turn. The V2 pocket
  refuses the rows before the recipe (#7790), so no job reaches it.
- **Stamp.** `pocket_v2_settings` now passes a conventional pocket, so the
  #8181 digest marks its v1 cache Stale under V2, and only under V2. The
  scoped salt `stamp_7795` (inside the same V2 branch of `stamp_full`)
  marks the same pockets: a path made before this change reads Stale once.
  Under the old planner no stamp changes.
- **Test setups.** Four setups roughed with the old planner beside a V2
  Contour, and they kept that path current by conventional milling, which
  V2 refused (`planner_compare`, `planner_compare::outside`,
  `mcp_planner`, `v2_mark`; and the pin
  `a_v1_roughing_that_v2_refuses_stays_current_under_v2`). They now set
  `pass_start` to Inside, which V2 still refuses by name (#7794). The
  record of `7793-v2-pocket-stock.md` named conventional milling for this.

**Why.** The issue's "Done means": V2 plans the option, and a comparison
law reads no gouge and no uncut stock. Rest machining and corner relief are
separate algorithms (a rest region from the earlier operations; a relief
at each sharp corner, which V2 refuses today, #7792). Each one gets its own
pins in its own PR.

**Dropped.**

- A reversed `LimitedRings` in the guide stage: a change of a shared stage
  for a permutation that the recipe can make.
- A clockwise helix for conventional milling: the entry stage tries the
  counter-clockwise hand first and the recipe requires the helix centred on
  the seed; the old planner does not turn its helix either.
- A salt on every conventional pocket: it would make each v1 path Stale
  with no change of that path.

**Cost to change later.** Low: one field of the recipe, one branch in the
adapter and in the recipe chain.
