## #7794 - V2 2D Pocket: entries, approach settings, picks, pass start and blends (part 1)

**Decided.** Under DEBUGGING V2 PATHS, 2D Pocket now plans the helix pitch
and the pass start side Inside. Each other option of the issue stays
refused by name, with its reason below. This is part 1 of the issue: the
PR says `Refs #7794`, and the options that need a kernel change (a ramp or
a pre-drilled entry into the pocket recipe, the lead settings of the
finish lap, turning-point blends) are left for later parts.

| Option | V2 | Proof or reason |
|---|---|---|
| Helix pitch of the entry (`approach.helix_pitch`, `approach.helix_angle`) | planned | The helix of each level descends at the angle of that pitch: atan(pitch / (2 pi r)) at the helix radius r, which the kernel never makes smaller. The angle wins over the pitch, as in `Approach::entry_pitch`. A pitch of 0 keeps the V2 law (the ramp angle of the links). |
| Helix pitch of the level transition (`links.helix_pitch`) | planned | Read as the old planner reads it (`descent::plan_arm`): only for a level after the first, and only with a Helix level transition. With no transition the old planner does not read it, and V2 does not either (the path is the same as with 0). |
| Pass start Auto, Inside | planned, one path | The rings of the pocket recipe grow from the helix opening out to the wall. With no island (V2 refuses each, #7791) that is the order of Inside: the core first, then out. Auto already planned that order. |
| Pass start Outside | refused: "does not plan the pass start side Outside" | Its first ring runs at the wall. In a closed pocket of solid stock that ring cuts a slot of the full tool width, over the load limit that the rings are read against. No V2 stage proves that slot. |
| Pre-drilled entry (`approach.predrilled`) | refused by name: "does not plan a pre-drilled entry yet" | First in the #3750 entry order. The pocket recipe accepts only a helix centred on its seed (`recipe_pocket::chain::centred`, `RECIPE_ENTRY_OFF_SEED`): a hole entry needs that recipe stage to change. Before, it was refused with the other approach settings; now by its own name. |
| Plunge, Ramp and Arc entries | refused: "enters by a helix only" | #3750 order: a cleared column needs credit for earlier cuts (V2 reads the stock as solid, `7786-v2-pocket.md`); a closed pocket has no air path; a ramp of the user needs the recipe to open its rings from a ramp, not a helix; a plunge into solid stock is never planned. |
| Start and exit picks | refused (unchanged) | The old 2D Pocket takes no picks either (`PICK_OWED`): there is no old path to compare against. |
| Other Lead in / Lead out approach settings (helix sense, minimum radius, lead-out, extensions, overlap, entry feeds, ...) | refused (unchanged) | The finish lap's leads are fixed numbers of #7786; mapping them is a later part. |
| Turning-point blends (`blend_turns`) | refused (unchanged) | The kernel has no blend stage (only the polar blend of the spiral guide); the links between rings are proved stay-down lines. A blend needs its own proof. |

**The pins of #3752 on this issue.**
- Pin 1 (the start side changes only the order): on the round pocket, Inside
  plans the path of Auto move for move, so the same rings; Outside is
  refused. The pocket of the pin (a square with a round island) is refused
  by V2 for each start side: the square's sharp corners (#7792) and the
  island (#7791). The pin as worded can run under V2 only after those.
- Pin 2 (no ramp along a pass into a dead end): each descent in the stock
  of the Inside path is a helix arc of the helix radius or a straight
  plunge into cleared stock (the finish laps); no descending line runs
  along a pass.
- Pin 3 (the #3750 entry order): the helix of the user enters each level;
  a pre-drilled entry, a plunge, a ramp and an arc are refused by name;
  nothing plunges into solid stock.

**Dropped.**
- Outside as the reversed ring order from the helix opening: the outer
  ring would be cut first after a bore at the centre, a full slot through
  solid stock, with no proof of the load.
- Planning a pre-drilled entry as a helix seeded at the hole: it would fly
  a helix where the user asked for a plunge down the hole, with no hole
  proof.
- A per-issue stamp salt: V2 output of the settings that it planned before
  does not change. A pocket with a pitch or Inside is now planned by V2,
  so the stamp of #8181 (`settings_planned`) already marks its v1 path
  Stale under V2, as for #7793 and #7796.

**Laws.**
- `machining2d::pocket_v2::entry_settings::tests::each_helix_descends_by_the_pitch_that_the_old_planner_reads`
- `machining2d::pocket_v2::entry_settings::tests::a_pre_drilled_entry_and_each_other_approach_setting_are_refused_by_name`
- `view_prefs::planner_compare::pocket::entry::v2_pocket_plans_the_inside_start_side_as_auto_and_refuses_outside_by_name`
- `view_prefs::planner_compare::pocket::entry::v2_pocket_helix_descends_by_the_pitch_of_the_old_planner`
  (V2 by the asked pitch; the old planner by it, rounded to whole turns)
- `view_prefs::planner_compare::pocket::entry::v2_pocket_enters_by_the_entry_order_or_refuses_by_name`

**Mutations.** Each one turned a law red and was reverted: Outside
planned as Inside; Inside let through for 2D Adaptive; the pre-drilled
refusal removed; every approach setting cleared (not only the two helix
settings); the transition pitch ignored; the transition pitch read with
no transition; the pitch read as an angle without the helix radius.

**The old planner's helix.** It rounds each helix up to whole turns, so its
pitch is the asked pitch or a little less (0.5625 mm for 0.6 mm over a drop
of 4.5 mm). V2 descends by the asked pitch exactly, with a last part turn.
Neither is steeper than the pitch asked.

**Cost to change later.** Low: one module (`pocket_v2_entry.rs`), one
function of the app adapter (`pass_start_refusal`).
