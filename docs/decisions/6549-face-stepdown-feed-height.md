## #6549 - Face stages by its stepdown and rapids to a feed height

**Decided.**

1. A Face with a stepdown uses the stock top when Top Z is empty. With both
   heights absent, it refuses the stepdown. An explicit Top Z below known
   stock stays the first level only when that first bite fits the stepdown.
   `stepdown_without_top_z_cuts_two_half_millimetre_passes`,
   `stock_within_one_stepdown_stays_one_level`,
   `a_stepdown_with_neither_stock_nor_top_refuses`, and
   `a_top_below_stock_must_still_obey_the_first_stepdown` pin these cases.
2. Clearance must be strictly above the first cut level. A Face with a
   stepdown also needs clearance at or above the material top. The staged
   ladder refuses if a step cannot advance at its actual Z, exceeds the pass
   budget, or leaves less than the posting separation margin between levels
   or between clearance and the first cut level. `face_stage.rs` defines the
   margin in `MIN_LEVEL_GAP`. `auto_staging_refuses_a_first_cut_at_or_above_clearance`,
   `auto_staging_checks_the_material_even_when_the_first_cut_is_below_clearance`,
   `face_ladder_cannot_lose_a_level_to_tolerance_or_post_rounding`, and
   `stepdown_must_advance_at_the_actual_coordinate_without_a_deeper_bite` pin
   the clearance, separation, and progress cases.
3. Each plunge uses the default plunge height over the known material,
   capped at clearance (`DEFAULT_PLUNGE_HEIGHT` in `approach.rs`). The
   previous cut level can lower the material estimate when both levels are
   unobstructed. Otherwise the plunge uses the stock top, or starts at
   clearance if stock is unknown. A lower keep-out that reopens material
   skipped by the previous level causes a refusal.
   `plunge_rapids_to_the_feed_height_over_the_stock`,
   `a_keepout_on_the_level_feeds_from_the_stock_top_not_the_level_above`, and
   `a_lower_level_cannot_reopen_stock_that_the_previous_level_skipped` pin
   the rapid stops and refusal.
4. The project stamp writes a scoped Face salt. The pin
   `the_6549_salt_moves_a_face_stamp_and_no_other_kind` compares the old and
   new stamp for Face and an unrelated 3D Pocket.
5. In the indexed guide, raise clearance and Top Z while keeping the stock
   and stepdown. This keeps the first pass within the selected stepdown.
   The guide identifies the screenshot as historical and shows the
   regenerated warning count beside it. The saved setup and warning count
   are pinned in `site/tests/test_guide_images.py`.

**Why.** MCP and saved files can provide a stepdown alone. The stock top
gives Face the material bound needed to honor it. A rounded-away level or
a previously skipped patch could leave a deeper cut than the user entered.
A feed height shortens the feed move through air above the material.

**Dropped.** Requiring explicit Top Z for every stepdown would exclude files
with a sufficient stock bound. Using a configurable plunge height would
add an approach parameter to the Face API and its callers. Guessing a depth
when both height inputs are absent could exceed the requested stepdown.
Increasing the indexed guide's stepdown would remove the original depth
limit from the example.

**Cost to change.** The level and feed-height rules live in `face_stage.rs`
and the keep-out comparison lives in `face_keep.rs`. A change to generated
moves needs a cache stamp update and a check of the shipped Face caches.
