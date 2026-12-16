## #7377 - An Adaptive fallback to Offset rings holds the post

**Decided.** Option (b) of the issue. A `Warning::StrategyFallback` with
the cause `Adaptive` now holds the post (`Warning::blocks_post`). Its text
says why and what to do: "... the rings do not keep the optimal load and
open with a full-width cut, so the post is held - the notes name each area
and why; to post, change the area or the tool until the Adaptive plan cuts
it, or cut it with a Pocket operation and a feed for a full-width cut".
The cause `PassStart` (a Pocket or Offset op whose "Pass starts at" side
was cut in the Auto order) stays advisory: those are rings that the user
chose. The Checks tab places the held warning in the "not judged" class,
so no check passes for that op. The rule covers each Adaptive ring
fallback: 2D, the start-side paths (Inside, Outside), and the 3D ladder's
levels. All of them write the same counted note.

**Why.**
- The Adaptive contract is a constant engagement at `optimal_load`. On
  the control 2 T pocket with the star cell forced off, the fallback rings
  slot down the stem with stock on both flanks: full width, 5x the load
  0.2, at the Adaptive feed (#7113). The pin
  `t_pocket_without_a_star_cell_falls_back_to_rings_named_once` measures
  this. Offset rings from a closed area's core always open this way, and
  inner corners raise their load as well. The rings cannot keep the load.
- The old text said that the post was not held because the rings are
  verified. That verification is for collisions and gouges, not for the
  load. The Prime Directive forbids a toolpath that is subtly wrong.
- The hold is the smallest safe change: one match arm in `blocks_post`,
  the text, and the UI class. The planner and the posted moves do not
  change.

**Dropped.**
- (a) Load control on the fallback rings, as the path kernel's
  `load::stage` does for Offset rings. It would plan a new opening (a
  spiral from the bore, or trochoids) for an area that the HSM plan
  already refused. That is a new algorithm in motion. The kernel stage is
  `pub(crate)` in pathkernel and is not wired to motion's 2D planner
  (Path kernel on main). It is too large for this issue.
- A measured hold (hold only where a ring move goes over the load plus a
  tolerance). Concave corners of offset rings go over the load nearly
  always. A per-move meter in motion would add code and hold almost the
  same set of areas.
- An accept action (a `needs_review` note that "Mark reviewed" clears).
  Each regeneration would write the note again. The user's way to accept
  rings is to choose them: a Pocket or Offset rings operation with its own
  feed.

**Effects.** An Adaptive op that falls back no longer posts. Its warning
names the areas through the notes. This reaches far: the HSM plan often
refuses the band round a part ("a channel ... too narrow and long", the
planning budget), and the Auto rings then cut the middle of the band
first, as a full-width slot. The test fixtures that posted such a
fallback (keep law, zero-margin island, shoulder, do not touch, copy
review, pocket migration, a turned 2D area, a sketch layer) now pin the
hold. Each one still pins that no other finding holds the post. Option
(a) is the way to post these areas again under Adaptive. A cache saved before #3542 (no cause)
reads as the Adaptive cause and holds as well. The feed question of #7113
is closed for the fallback: rings at the Adaptive feed are never posted.

**Cost to change.** When the rings get load control (or #7376 and #5568
remove the fallback on these shapes), the arm in `blocks_post`, the text
in `warning_text.rs`, the class in `check_class.rs` and the pins in
`strategy_fallback.rs` and `pocket_hsm_start_tests.rs` change together.
The test-only switch `adaptive::STAR_OFF` (cfg(test)) keeps the T pin on
the fallback path after #7376.
