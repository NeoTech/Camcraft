## #5608 - 2D Pocket Auto starts at an outer loop that lies in open air

**What was decided.**

- The 2D Pocket arm of the generator gives the ring planner the judged
  stock footprint when `pass_start` is Auto (the same footprint the 2D
  Offset reads, `pass_start_stock::footprint`). A side that the user
  chose (Inside, Outside) is passed as before, with no footprint.
- `ring_side::resolve` has one new case for a pocket (Auto, not round a
  part, footprint known): when the strategy is a ring strategy
  (Waterline, Offset rings), the cutter-centre area has an island, and
  each outer edge of that area stands off the stock wall all round (the
  same `on_wall` test that #3744 uses round a part), Auto is Outside,
  with the footprint kept. In each other case the pocket keeps the
  core-first Auto with no footprint, byte for byte as before.
- This replaces a part of the #3354 decision ("with Auto,
  `pocket_started` is that function byte for byte"): on the fig8 2D
  Pocket with Outside containment the area runs past the stock, so Auto
  now cuts each level from the stock edge in. The pin
  `fig8_pocket_auto_keeps_the_core_first_order` became
  `fig8_pocket_auto_starts_at_an_outer_loop_in_open_air`, and the golden
  `kernel_pocket2d_fig8_waterline_auto.cl` was written again.

**Why.** On a level that cuts through the stock, the core-first order
cuts the rings next to the island through first. The skin between them
and the stock edge is then joined to nothing and comes loose (the report:
a strip 6.5 x 97 mm, with no warning). Outside keeps the skin joined to
the part until the last ring. Prime Directive: a silent unsafe path is
the worst failure.

**Considered and dropped.**

- Give the pocket `around_part` = true: `resolve` then picks Inside for
  each pocket whose outer edge is on stock, which changes every pocket
  golden and adds full-width wall cuts to ordinary pockets.
- Resolve to Outside without the footprint (the same input as a user's
  Outside): each start ring then reads as a wall, and the path says
  "the outer edge of this area is a wall in the stock", which is false
  here.
- A pocket with no island: nothing is freed between rings and an island,
  so it keeps the core-first Auto.

**Cost to change later.** Low: one branch in `ring_side::resolve_pocket`
and one `StartSide` in the 2D Pocket arm of `generate.rs`. The avoid and
rest pocket arms still take Auto as core-first (not in this change).
