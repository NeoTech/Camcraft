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
- **A pocket with an island stays refused by name.** #7791 (merged to `main`
  after this work began) clears such a pocket by circles along its centre
  line, and its circles and laps run the climb way only. Without the refusal
  a conventional pocket with an island would be cut climb and no text would
  say it. Several pockets without islands are planned: each one is planned
  alone, so each one runs conventional.
- **2D Offset follows.** It is the 2D Pocket's rings (`offset_v2`, #4884, no
  geometry and no setting check of its own), so conventional milling is
  planned there too, with the same refusal round an island in its own name.
  Its cache needs no salt: the #8181 digest marks it, because
  `offset_v2_settings` reads `pocket_v2_settings`.
- **The zigzag rows refuse conventional milling by name**
  (`RECIPE_ROWS_DIRECTION`): rows run both ways in turn. The V2 pocket
  refuses the rows before the recipe (#7790), so no job reaches it.
- **Stamp.** `pocket_v2_settings` now passes a conventional pocket, so the
  #8181 digest marks its v1 cache Stale under V2, and only under V2. The
  scoped salt `stamp_7795` (inside the same V2 branch of `stamp_full`)
  marks the same pockets: a path made before this change reads Stale once.
  Under the old planner no stamp changes.
- **Ends a workaround of #7793.** `7793-v2-pocket-stock.md` (lines 61-67)
  named conventional milling as a way to keep a v1 roughing current under
  V2 when V2 refuses its outline only (islands, sharp corners; the stamp
  reads the settings, not the outline). A conventional pocket now passes
  `pocket_v2_settings`, so that roughing reads Stale under V2 as a climb one
  does, and V2 refuses its outline by name. The way out is now `DEBUGGING V2
  PATHS` off, or Pass start Outside, which V2 refuses by name (#7794). That
  record is not edited here: a decision file is edited by its own PR.
- **Test setups.** Five setups roughed with the old planner beside a V2
  Contour, and they kept that path current by conventional milling, which
  V2 refused: `planner_compare`, `planner_compare::outside`, `mcp_planner`,
  `v2_mark` and the pin `a_v1_roughing_that_v2_refuses_stays_current_under_v2`
  (`planner_compare_pocket_stamp`). They now set `pass_start` to Outside,
  which V2 refuses by name (#7794) for a lasting reason (a full-width slot
  at the wall); Inside might be planned by #7794. The stock pin
  `planner_compare_pocket_stock::a_v2_roughing_with_stock_to_leave_carries_the_v2_contour_of_its_wall`
  is the sixth change: it resets `pass_start` to Auto, so that V2 plans its
  roughing. The record of `7793-v2-pocket-stock.md` named conventional
  milling for this.

**Why.** The issue's "Done means": V2 plans the option, and a comparison
law reads no gouge and no uncut stock. Rest machining and corner relief are
separate algorithms (a rest region from the earlier operations; a relief
at each sharp corner, which V2 refuses today, #7792). Each one gets its own
pins in its own PR.

**Dropped.**

- The circles round an island mirrored for conventional milling: it is a new
  plan with its own load reading and proofs, not a change of direction of the
  rings. It is open in #7795.
- A refusal of conventional milling in 2D Offset: the two kinds cut the same
  rings, and the old planner cuts both conventional.
- A reversed `LimitedRings` in the guide stage: a change of a shared stage
  for a permutation that the recipe can make.
- A clockwise helix for conventional milling: the entry stage tries the
  counter-clockwise hand first and the recipe requires the helix centred on
  the seed; the old planner does not turn its helix either.
- A salt on every conventional pocket: it would make each v1 path Stale
  with no change of that path.

**Cost to change later.** Low: one field of the recipe, one branch in the
adapter and in the recipe chain.
