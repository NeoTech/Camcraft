## #6549 - Face stages by its stepdown and rapids to a feed height

**Decided.**
1. A Face with a stepdown and no Top Z stages from the stock top, when the
   stock stands over the finished height by more than one stepdown. The
   levels are the ladder of Top Z, with the stock top as Top Z (stock 1 mm,
   stepdown 0.5 gives levels 0.5 and 0.0). The path carries a note that
   says so. A stock top that is unknown, or within one stepdown of the face,
   keeps the one level as before.
2. Each plunge rapids to a plunge height (2 mm, the default of the
   approach) over the material it meets, then feeds down at plunge feed.
   The material is the stock top on the first level, and the level above on
   later levels (the stock top when a keep-out can have spared a column of
   the level above). With no stock top and no level above, the drop starts
   at the clearance plane, as before. The stop is never above the clearance
   plane.
3. The change is scoped by a Face salt in the stamp (no change of
   `GENERATOR_OUTPUT_VERSION`): only Face caches read Stale once.

**Why.** The UI offers a Stepdown field only when "Stage down to Cut Z" is
on, but MCP and saved files can set a stepdown alone, and it was ignored
without a word: 1 mm of stock went in one pass. A stepdown that is set and
not obeyed is a silent wrong result (Prime Directive). A plunge of 26 mm
in air at plunge feed wastes time and is the feed height the other
operations already keep.

**Dropped.** (a) Refusing a stepdown without Top Z: it would break files
that carry one. (b) Reading the approach's own plunge height in Face: the
facer has no approach parameter, and a new field on the facer would touch
every caller; the 2 mm default is the same one. (c) Staging when the stock
top is unknown: nothing says how deep the cut is.

**Cost to change.** Small: the two helpers are in `face_stage.rs`. A change
of the plunge height moves every posted Face again and needs a new salt.
