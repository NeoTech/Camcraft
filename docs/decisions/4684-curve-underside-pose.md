## #4684 - The curve 5-axis pass refuses down-facing poses and links through the part

Two rules close the defect class.

1. Pose rule. The curve pass reaches each chain from above: a vertical
   descent, a vertical rise and travel on the hop plane. A station whose
   tool axis points more than 1e-6 below the horizontal sits under a
   down-facing contact. The pass refuses it by drive curve and station
   number. A horizontal axis (a wall contact) stays legal.
2. Link audit. After the stream is built, each rapid and plunge is swept
   as the ball that it carries (the segment between the ball centres).
   The pass refuses the first link whose ball comes nearer than
   `r - band` to any facet. The distance is exact: a crossing test, then
   the endpoint and edge distances.

Dropped: skip the contact with a note. A skipped station leaves a gap in
a picked chain, and the user asked for the whole chain. Dropped: a new
approach that comes from below or from the side. That is a new link
strategy (effort:max) and needs a machine reach check.

3. Verifier backstop for the shank on links (review of PR #4759). The
   pose rule does NOT keep the shank above the ball. For z >= 0 the
   shank is at or beside the ball: a horizontal pose puts it at the
   height of the ball centre. A curve 5-axis path verifies as
   `Mode::Envelope`, and in that mode law (b2) does not run. Law (c)
   skips rapids, and the #4062 sweep read only vertical rapids. So a
   sideways hop under a lean could take the shank through a taller
   feature with no warning. The envelope rapid sweep
   (`crates/sim/src/verify/solid.rs` `envelope_rapid_hits`, called from
   `engine.rs`) now judges EVERY rapid with the whole stack (edge, shank
   and holder) against the part. A hit is `RapidInPart`, which blocks
   the post. A plunge stays with law (c) (`ShankHit`).
   - Scope: this widens a verifier law for each `Mode::Envelope` kind:
     3D finish, curve 5-axis, swarf, advanced swarf, 5-axis contour,
     5-axis parallel and 5-axis flow. Nose-centre turning paths stay
     out, as before.
   - The #4211 lift rule now reads a lift up the tool's own axis, posed
     or upright: the edge's start pose out of a cut is the finish law's
     (it can touch by the finish tolerance). The shank, the holder and
     the edge's rise column are judged. A lift whose pose turns along it
     takes the whole stack.
   - A rapid out of a cut, under the pose that the cut held, judges
     its edge with the finish tolerance as the budget, and its shank
     and holder with the gouge tolerance. The finish law lets the cut
     end with the edge up to the finish tolerance inside the model.
     The swarf links leave the blade wall sideways from such a pose
     (0.01 to 0.1 mm in, read on the blade fixture), and the shank and
     holder are clear there. A rapid that drives the edge deeper than
     that budget is a `RapidInPart`.
   - Why one rule in the verifier: it closes the class for each
     envelope kind and each link shape. A shank sweep in the curve
     link audit only would leave the other kinds open.
   - Dropped: a shank sweep in `audit_links`. It covers only the curve
     pass, and it needs the holder stack that the verifier already has.
   - Dropped: posed rapids only. An upright lateral rapid can take a
     wide holder past a wall that the ball footprint of law (d) does
     not see. The whole set costs one sweep for each rapid.

To change this later, change the pose rule and the link audit together:
a pass that can approach from the side needs both.
