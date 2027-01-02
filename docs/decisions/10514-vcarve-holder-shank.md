## #10514 - V-Carve shank/holder reach and straight-down rapid stack checks

**Decided:**

1. `Mode::Carve` is no longer excluded from reach laws (c), (c3), (c4) and (c5):
   - Removed `Mode::Carve` from the stand-downs in `crates/sim/src/verify/reach.rs`, `kerf_reach.rs` (which also gates `wide_reach`), `engine.rs` (the `acquit_ceiling` gate), and `reach_reference.rs`.
   - In `sample_batch.rs` and `reach_reference.rs`, `edge_is_part` is now `false` for `Mode::Carve` as well as `Mode::Engrave`. The region of a V-Carve is the carved face or outline, so material outside it is standing stock rather than assumed part (part walls and islands remain judged by `deepest_island` and by `mark_law`'s unlowered `stack_hits`).
   - Removed `Mode::Carve` from `stamp_9000::judged` (so `stamp_9000` and `stamp_9921` cover V-Carve) and added `stamp_10514` to salt saved V-Carve paths whose shank, neck, or holder can enter standing stock (matching `stamp_9814`'s pattern for Trace and Engrave), plus Engrave/Trace on stock whose wide band can dip below the stock top.
2. Law (d6) (`crates/sim/src/verify/rapid_stack.rs`) now checks upright straight-down rapids (`m.to.z < m.from.z - z_tol`) in `Reads::Stack` for `Mode::Carve` and `Mode::Engrave`, reporting `Warning::ShankHit` at the straight-down rapid into standing stock when the cutter itself is not already flagged by `RapidInStock`.
3. In `crates/app/src/operation/rapid_stack.rs`, the pattern-folder copies loop filters `lateral` to moves with XY travel so straight-down rapids at copies stay with `rapid_copies::rapids` (`Reads::Whole`), preserving `RapidInStock` for the cutter before `ShankHit` for the holder.

**Why:** The Prime Directive. In a slot cut from Z30 to Z10, a V-Carve at Z10..Z8 with a 40 mm holder starting 12 mm above the tip plunged straight down to holder bottom Z24 (6 mm into the stock) and fed down to Z20 (10 mm into the stock), and posted cleanly with no finding.

**Checked and left unchanged:**

- `Mode::Area` / `Mode::Boundary` straight-down rapids in `rapid_stack` (`Reads::Stack`): enabling them globally caused false `ShankHit` regressions in `slot_stack_9000::an_opening_cut_before_the_part_was_turned_over_reads_as_air` and `low_hop_carried_9001::cut_carry::a_holder_beside_the_hole_is_read_at_the_first_place_with_copy_1_off`, because turned/carried setups without a sure prior grid fall back to the uncut raw box in `rapid_stack`. `rapid_stack_tests.rs` also explicitly pins `Mode::Boundary` straight-down rapids as excluded. Extending straight-down `rapid_stack` to those modes belongs in a separate issue once `rapid_stack` receives cut prior grids across turned/carried setups.
- `Mode::Mark` (Engrave and Trace of a drawn sketch, or of a part in a setup with no stock): left standing down in laws (c)/(c4)/(c5) as decided in `#9814` and `#9822`, because `mark_law` owns those stacks and `#9148` tracks drawn-sketch mark handling.
- Two setups with a fitting 10 mm holder in a 20 mm slot: `ShankHit` is absent, while the existing two-setup `RapidInStock` hold remains out of scope here (row 7 of `mkinney`'s table on `#10514`).
- Engrave and Trace in the same slot: already held on cutting feeds by `#9814`/`#9822` (10 feed `ShankHit`s on our repro); they now also report `ShankHit` on the straight-down rapid into stock when the cutter clears the wall.

**Considered and dropped:**

- Leaving `edge_is_part = true` for `Mode::Carve`. That would label standing stock outside a carved face outline as `part: true`, blocking stock-shell acquittal for clear carves beside walls.
- Enabling straight-down `rapid_stack` globally across all modes in this PR (see regressions above).

**Cost to change later:** Small: one match arm in each of `reach.rs`, `kerf_reach.rs`, `engine.rs`, `sample_batch.rs`, `reach_reference.rs`, and `stamp_9000.rs`; one `matches!` guard in `rapid_stack::trace`; the `lateral` filter in `operation/rapid_stack.rs`; and `stamp_10514.rs`. No stored field or file format changes.
