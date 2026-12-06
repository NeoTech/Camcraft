## #4719 - Fed vertical retract for 2D Pocket

**What was decided:** Add an optional `retract_feed: Option<f64>` (mm/min) on
`links::Approach`, scoped to 2D Pocket for this first slice. When set to a
finite positive value (at most `1e6` mm/min), every vertical lift out of a
cutting level feeds straight up at `retract_feed` to that level's existing
rapid-to-feed switch height (reading `feed_start` when stated, else
`min(mat_top + plunge_height, max(hop_z, mat_top))`), then rapids straight up
to the retract or clearance height. A lift whose target lies at or below the
switch height feeds for its entire length; a downward move or a lift starting
at or above the switch height remains rapid. `None` (default) preserves the
exact existing rapid vertical retract path and operation stamp digest.

**Why:** Storing `retract_feed` on `Approach` alongside `ramp_feed`,
`plunge_feed`, `predrilled`, and `feed_start` keeps the option where operators
and MCP callers already configure entry/link feeds, avoids touching every
non-pocket `OpParams` constructor, and prepares for widening to other 2D
operations without a wire-shape change. Tracking each level's `lift_mat_top`
before advancing `WalkState::above` ensures level-to-level lifts use the
switch height of the level being left rather than the next level below it.
Gating `.camproj` saves on conditional `RETRACT_FEED_PROJECT_VERSION = 93`
(while keeping `PROJECT_VERSION = 88` when `retract_feed` is `None`) ensures
older CamCraft builds refuse files with an explicit retract feed instead of
silently reverting to rapid retracts, while leaving all ordinary saves
unchanged. v93 stands above main's conditional v89 (#3592, trunnion mount),
v90 (#4303, contour finish) and v91 (#4596, model group), so a v89, v90 or
v91 reader refuses a retract-feed file; the writer takes the highest step the
document needs.

The step was v91 until `main` took v91 for model groups (#4596). The takeover
merge of `main` (2026-12-04) moved it to v93. Dropped: v92, because open PRs
#5464, #5118 and #4600 already use v92, and a second collision would need one
more renumber. This build does not know v92 and refuses a v92 file.

v93 is not the next ladder number above `PROJECT_VERSION` (88). A later ladder
step would otherwise read a v93 file (the v88 shape plus the key) as the new
version and skip that step's migrations. A const assert
`PROJECT_VERSION == 88` beside `RETRACT_FEED_PROJECT_VERSION` stops the build
when the ladder moves, so a person maps v93 again (review of #5217; the class:
a conditional file step that is not the next ladder number).

Level links that stay down (keep-down with ramp or helix to depth) also feed
their vertical lift up to the departed level's switch height when
`retract_feed` is set. The issue's "Done means" asks that links which stay down
keep their behaviour; their cutting moves and descents do, and only the vertical
lift out of the level, which was a rapid, now feeds. A fed lift is never less
safe than a rapid one, so this slice takes the fed choice for every vertical
lift out of a level rather than a rapid for some of them.

**What was considered and dropped:**
- Adding a top-level field on `OpParams::Pocket` (rejected: duplicates the
  `Approach` feed vocabulary and would force a second migration when other 2D
  kinds adopt fed vertical retracts).
- Encoding "unset" as `0.0` (rejected: `Option<f64>` distinguishes unset rapid
  from an invalid explicit `0.0` feed rate, omits the key naturally in JSON,
  and resets cleanly via `null` in MCP patches).
- Stepping unconditional `PROJECT_VERSION` (rejected: breaks compatibility for
  unrelated documents that never set a retract feed).

**Cost to change later:** Widening `retract_feed` to other 2D `Links` kinds is
a small follow-up: relax `retract_feed_elsewhere` and `generation_links`, wire
the kind's lift call sites through `fed_retract::lift_approach`, and expose
the existing UI row on those kinds. Folding `RETRACT_FEED_PROJECT_VERSION`
into the unconditional ladder is the work the `PROJECT_VERSION == 88` assert
asks for at the next ladder step.
