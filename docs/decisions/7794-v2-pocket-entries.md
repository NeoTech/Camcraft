## #7794 - V2 2D Pocket: entries, approach settings, picks, pass start and blends (part 1)

**Decided.** Under DEBUGGING V2 PATHS, 2D Pocket now plans the helix pitch
and the pass start side Inside. Each other option of the issue stays
refused by name, with its reason below. This is part 1 of the issue: the
PR says `Refs #7794`, and the options that need a kernel change (a ramp or
a pre-drilled entry into the pocket recipe, the lead settings of the
finish lap, turning-point blends) are left for later parts.

| Option | V2 | Proof or reason |
|---|---|---|
| Helix pitch of the entry (`approach.helix_pitch`, `approach.helix_angle`) | planned, capped as the old planner caps it | The pitch asked is read as in `Approach::entry_pitch` (the angle wins over the pitch, at the helix radius r). It is capped as the old planner caps it (`links::helix_turns`, `links.rs:300`): the old planner's drop of the level in whole turns of at most that pitch, so at least one whole turn (the least cap of each start the old planner can take on that level, below). That cap is then fitted in whole turns to the V2 drop of the level (each V2 helix starts at the top plus the air, #7786), and the helix descends at atan(fitted / (2 pi r)). So for every job with a pitch or an angle set, each helix starts exactly at the top plus the air, never over the clearance plane, takes at least one whole turn, and is never steeper than the old planner's helix of the level nor than the pitch asked. With no pitch and no angle set (and no transition pitch), V2 keeps its own law (the ramp angle of the links), byte for byte the path that main plans; that law is main's and is not bound by the old planner's helix. |
| Helix pitch of the level transition (`links.helix_pitch`) | planned, capped as above | Read as the old planner reads it (`descent::plan_arm`, `descent.rs:252`): only for a level after the first, and only with a Helix level transition. A transition pitch of 0 there is the old planner's own law, one turn for each 2 r of drop (`helix_turns`), not the entry's pitch; when the entry has no pitch either, V2 keeps its ramp-angle law, the path that V2 planned before #7794 (so no V2 path that was planned before changes). A transition pitch with the entry's pitch 0, or with no transition, was refused before: it now follows the old planner's law on every level, as the old planner reads it (an entry pitch of 0 is its 2 r law on the first level, and on every level with no transition), capped as above. So the same laws hold for it: never over the clearance plane, at least one whole turn, never steeper than the old planner. |
| Pass start Auto, Inside | planned, one path | The rings of the pocket recipe grow from the helix opening out to the wall. With no island that is the order of Inside: the core first, then out. Auto already planned that order. |
| Pass start Inside with an island | refused: "does not plan the pass start side Inside with an island yet" | Inside starts at the walls of the island (`PassStart::Inside`). V2 clears a pocket with an island by circles along its centre line, from the widest place (#7791, merged after part 1 began). Before, V2 refused each start side but Auto, so no path is lost. |
| A helix pitch, a helix angle or a transition pitch with an island | refused: "does not plan a helix pitch or a helix angle for a pocket with islands yet" | The circles round an island open from a helix of their own, on the ramp angle of the links; it reads no pitch. Without the refusal the pitch of the user would be dropped without a word. Before, V2 refused each pitch, so no path is lost. With no pitch the pocket with an island plans as on `main`. |
| Pass start Outside | refused: "does not plan the pass start side Outside" | Its first ring runs at the wall. In a closed pocket of solid stock that ring cuts a slot of the full tool width, over the load limit that the rings are read against. No V2 stage proves that slot. |
| Pre-drilled entry (`approach.predrilled`) | refused by name: "does not plan a pre-drilled entry yet" | First in the #3750 entry order. The pocket recipe accepts only a helix centred on its seed (`recipe_pocket::chain::centred`, `RECIPE_ENTRY_OFF_SEED`): a hole entry needs that recipe stage to change. Before, it was refused with the other approach settings; now by its own name. |
| Plunge, Ramp and Arc entries | refused: "enters by a helix only" | #3750 order: a cleared column needs credit for earlier cuts (V2 reads the stock as solid, `7786-v2-pocket.md`); a closed pocket has no air path; a ramp of the user needs the recipe to open its rings from a ramp, not a helix; a plunge into solid stock is never planned. |
| Start and exit picks | refused (unchanged) | The old 2D Pocket seats them since #3325. The V2 rings open from their own helix, so a start pick needs the recipe stage that the pre-drilled entry waits for too: a later part. |
| Other Lead in / Lead out approach settings (helix sense, minimum radius, lead-out, extensions, overlap, entry feeds, ...) | refused (unchanged) | The finish lap's leads are fixed numbers of #7786; mapping them is a later part. |
| Turning-point blends (`blend_turns`) | refused (unchanged) | The kernel has no blend stage (only the polar blend of the spiral guide); the links between rings are proved stay-down lines. A blend needs its own proof. |

**The pins of #3752 on this issue.**
- Pin 1 (the start side changes only the order): on the round pocket, Inside
  plans the path of Auto move for move, so the same rings; Outside is
  refused. The pocket of the pin (a square with a round island) is refused
  by V2: the square's sharp corners (#7792), and Inside and Outside with an
  island. The pin as worded can run under V2 only after those.
- Pin 2 (no ramp along a pass into a dead end): each descent in the stock
  of the Inside path is a helix arc of the helix radius or a straight
  plunge into cleared stock (the finish laps); no descending line runs
  along a pass.
- Pin 3 (the #3750 entry order): the helix of the user enters each level;
  a pre-drilled entry, a plunge, a ramp and an arc are refused by name;
  nothing plunges into solid stock: each helix takes at least one whole
  turn of its drop, however steep the pitch asked.

**2D Offset (#4884) follows.** It is the rings of the 2D Pocket (`offset_v2`
has no geometry and no setting check of its own), so the same pitches and
Inside are planned there, with the same laws, and the same refusals speak in
its own name. This replaces "Start side: Auto only" of
the 2D Offset decision (#4884) for an area with no island.

**Dropped.**
- The pitch read in the helix of the islands: its helix is made smaller
  where the widest place is narrow, so the pitch, the cap and the compare
  with the old planner need their own proof at that radius.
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
- `machining2d::pocket_v2::entry_settings::tests::a_steep_pitch_is_capped_at_the_old_planners_whole_turn`
- `machining2d::pocket_v2::entry_settings::tests::a_deep_stepdown_is_never_steeper_than_the_old_planners_helix`
- `machining2d::pocket_v2::entry_settings::tests::the_fitted_pitch_gives_the_kernel_whole_turns_from_the_top_plus_the_air`
- `view_prefs::planner_compare::pocket::entry::v2_pocket_helix_descends_by_the_pitch_of_the_old_planner`
  (both capped at whole turns; V2 never steeper than the old planner, never over the clearance plane)
- `view_prefs::planner_compare::pocket::entry::v2_pocket_enters_by_the_entry_order_or_refuses_by_name`
- `machining2d::pocket_v2::entry_settings::tests::a_pitch_or_an_angle_with_an_island_is_refused_by_name`
- `view_prefs::planner_compare::pocket::entry::v2_with_an_island_refuses_inside_and_each_pitch_by_name`
- `view_prefs::planner_compare::pocket::offset::v2_offset_plans_inside_and_the_helix_pitch_as_the_pocket`

**Mutations.** Each one turned a law red and was reverted: Outside
planned as Inside; Inside let through for 2D Adaptive; the pre-drilled
refusal removed; every approach setting cleared (not only the two helix
settings); the transition pitch ignored; the transition pitch read with
no transition; the pitch read as an angle without the helix radius; the
transition pitch on the first level too; the helix 1% steeper; the pitch
winning over the angle; the angle refused again; a transition pitch of 0
read as 0 (the ramp law) or as the entry's pitch; the pitch asked sent
uncapped to the kernel; the fit without the old planner's cap; the cap
without the fit; `FIT` at 0; the old planner's first drop from the top
without the plunge height; the V2 drop without the air; the first level
capped as a later one; whole turns rounded down; a later level's cap from
the level above alone, or from the lifted start alone; the first level's
start not clamped at the clearance plane; the retract plane's start left
out; 4 r for the 2 r law; a transition pitch with the entry's pitch 0 kept
on the V2 law at the first level.

**The cap of a steep pitch (#8786 pre-review).** The kernel makes whole
half-turns of the asked pitch from the level up to the top plus the air,
with no upper bound: before the cap, an angle of 89 degrees (540 mm a turn
at r 1.5) started the helix 255 mm over the clearance plane and cut a
2.5 mm level in 0.005 of a turn, in effect a plunge into solid. The old
planner caps the same setting at one whole turn for its drop of the level.
V2 now takes the old planner's cap and fits it to its own drop:

    cap    = d1 / max(1, ceil(d1 / pitch))   d1: the old planner's drop
    fitted = d2 / max(1, ceil(d2 / cap))     d2: (top - level) + air

d1 runs from the plunge height over the top at the first level, never
over the clearance plane (`descent::descent_from`). At each later level the
old planner's start depends on the link of the level (`ladder_links`): after
a lift to the clearance or the retract plane it starts at the plunge height
over the level above, never over that plane (`start_plane::lifted_from`);
after a keep-down link, or where the lifted plan stands down to the floor
plan (`push_lifted`), on the level above itself. The cap is a sawtooth of
d1 (not monotonic: 10 mm at pitch 10 is one turn of 10, 12 mm is two of 6),
so V2 takes the least cap over those starts. An earlier head took d1 from
the level above alone, and was up to 1.52 times steeper than the old
planner on a deep stepdown (z-100 / 20, pitch 20: 16.75 a turn against the
old planner's 11); the #8786 re-check found it.
fitted is raised by 1e-12 of itself, so that the kernel's half-turns,
rounded up, come out at exactly 2 ceil(d2 / cap) and not one more. Each
V2 helix is then a whole number of turns from the top plus the air, at
most the old planner's pitch of the level. On the round pocket of the app
pin (the old planner 4.5 mm at each level from the plunge height, or 2.5 mm
at the second from the level above; V2 3 and 5.5 mm), 0.6 mm a turn gives
the old planner 0.5625, V2 0.5 and 0.5; 89 degrees gives the old planner
4.5, V2 3 and 1.833. A refusal by name of a steep pitch was
dropped: the cap plans what the old planner plans, never steeper.

**With the bound of #8896** (`8896-v2-helix-clearance.md`: no helix starts
above the clearance plane, and a lowered one is said in a note). Each level
first asks for its own angle, then `under_clearance` reads it. A pitch is
already fitted to start exactly at the top plus the air, which is never above
the plane, so only levels on the ramp angle of the links are lowered. The
note compares each level with the angle that this level asked
(`helix_start::flattest`), not with one angle for the pocket: a pitch flatter
than the ramp angle is not a lowered helix.

**Air time of a fine pitch.** Each V2 level's helix descends from the top
plus the air through each level already cleared (#7786), at the fitted
pitch: a fine pitch adds plunge-feed time in air (0.5 degrees at r 0.9:
91.5 turns at the second level against the old planner's 82). It follows
the #7786 design, and is left as it is.

**Cost to change later.** Low: one module (`pocket_v2_entry.rs`), one
function of the app adapter (`pass_start_refusal`).
