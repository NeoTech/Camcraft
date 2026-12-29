## #8310 addendum - V2 2D Contour lead-out runs at the cut feed

**Decided.** Match the old 2D Contour planner (`push_lead_out` in `contour.rs`,
`contour_avoid_emit.rs`, and `contour_avoid_stay.rs` all pass `p.feed`): the
V2 2D Contour lead-in runs at the lead feed `lf`, and the lead-out runs at the
cut feed `cp.feed` (`feed` in `contour_v2_comp::lines`) across `In computer`,
`In control`, and `Wear`. `contour_v2_comp::span` now takes `lf` from its
caller instead of recomputing it.

**Updates.** Supersedes point 2 of `#8310` (`RECOMMENDED.md`, formerly
`docs/decisions/8310-v2-contour-approach.md`) where both leads were said to
run at the lead feed. No stamp bump is needed because V2 paths remain OFF by
default and held at the post.

**Cost to change.** Trivial: three feed arguments in `contour_v2.rs` and
`contour_v2_comp.rs`, plus test updates covering `In control` and `Wear`.
