# 6174 - a downward rapid meets the skin its fresh corner sweeps

Decision: in `LeaveLaw::cleared_to` the cleared run starts at `lo` (not
`lo + corner`) for a downward vertical rapid when no earlier feed passed the
axis at height `lo`. A lift, and a downward rapid after a feed at `lo`, keep
the old start.

Why: the corner of a downward rapid that ends at `lo` sweeps the band
`[lo, lo + corner]` fresh. The skin there is not cut.

Cache: verify verdicts and the generated links are cached. The scoped salt of
#5680 (3D Pocket with a thicker leave ahead) gets one more tag,
`downward-skin-6174`. Only those caches read Stale once. No other stamp moves.
No committed example carries that scope, so none is restamped. The quick gate
runs `example_catalog`, and the gate job also runs `example_catalog_adaptive` and
`example_catalog_edge_work` by name; the light lane runs too. Both are green on the
final head (log named in the PR body). Test: `the_downward_skin_tag_moves_only_the_stamp_behind_a_thicker_leave`.

Dropped: a global `GENERATOR_OUTPUT_VERSION` bump. It would stale every cache
for a change that touches only one operation kind.
