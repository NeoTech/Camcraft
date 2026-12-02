# #4673 Rotary Parallel pinning

## Decision

Keep the bundle's two obligations as separate named tests in
`crates/app/tests/rotary_parallel_keyway.rs` over one shared keyed-bar fixture:

- `rotary_parallel_keyway_a_band_precedes_b_band` identifies the two bands by
  the cutter-centre path heights and proves every A feed move occurs before
  every B feed move. It does not use pass counts as an ordering proxy.
- `a_keyed_bar_cut_all_the_way_round_leaves_only_the_corner_rest` keeps the
  existing rest pin name, allows the known keyway-corner envelope verdict only
  when its gouge is within tolerance and `rest_mm <= 2.0`, and reuses that
  real warning's keyway move index to prove a synthetic oversized-rest verdict
  is not exempt.

No production, motion, or safety path is changed. This decision and the tests
were prepared without running Cargo or generation gates; the coordinator must
schedule independent verification.
