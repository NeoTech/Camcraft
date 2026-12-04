## #4629 - The exit lead-out and the descent plan in their level

**Decided.** The entry stage of the path kernel holds the exit lead-out and
each descent stretch at the depth of the level to the law of #4300: the
path in the plane crosses no cut made or planned, no stay-down link and no
lead of the level. The check is the one of PR #4628 (`entry::level::crosses`
over `entry::level::moves`).

- `EntryPlanner::exit_in_level(last, region, cleared, level)` is new. The
  stage skips each lead-out arc that crosses a move of the level and tries
  the other side and the smaller radii. Where no arc is left, the tool goes
  straight up, and the exit names the fallback `LEAD_OUT_CROSSES`. The
  provided form drops a crossing lead-out with the same named fallback. A
  straight retract is always safe, so the exit is lifted, not refused.
- The level of the exit is all cuts of the level as made, with all
  stay-down paths and leads. The drivers (`kernel_level::plan_level`, the
  law kit `run`) call `exit_in_level`.
- A descent (helix, ramp, any kind) is checked only on its stretches at the
  depth of the level (`entry::descent_at_depth`). The stage skips an entry
  whose stretch there crosses a move, with the named reason
  `DESCENT_CROSSES`, and tries the next kind. The provided form of
  `entry_in_level` refuses it by that name.

**Why.** The verifier's crossing law (`sim::verify::crossing`) holds feeds
"at shared depth". A helix or a ramp runs above the level until its last
point, so a cut of the level under its circle or slope is no crossing: in
that place the tool cuts air or stock that the cut takes later. A check of
the whole helix circle in the plane refused 26 of the law-kit runs (a helix
of a stand-in planner over the next ring, 0.13 mm away with constant
engagement) and would shrink or refuse real helices next to dense rings, a
legal program refused. The issue asks for the helix and the ramp "the same
way as the stay links"; the stay links are feeds at the depth of the level,
so the same law applies to the part of the descent that is a feed there.

**Dropped.**
- A check of the whole helix circle and ramp path in the plane (the first
  form of this PR): it refuses safe entries, as above.
- A refusal of the exit where the lead-out crosses: a lift is safe.
- The descent as a move of the level for later links: it is above the
  level except its end on the cut start.

**Cost to change.** `exit_in_level` is one more provided method of the
trait; the stand-in planners of the tests keep it. A planner that makes a
flat stretch at depth is held by `descent_at_depth`.
