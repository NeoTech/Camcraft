## #9650 - An upright bar turned about its own axis is the same bar

**Decided.** `sim_frame` reads a cylinder whose axis stands on the machine
Z (up or down), turned by any angle about that axis, as its unturned twin:
the same diameter and height, its floor at its lower end, no turn. This is
one law for every reader of `sim_frame` (the program sim, the carried body,
the viewport's traced stock, the stock page note). A bar tilted off the
machine Z stays refused by `OBLIQUE_STOCK`, as #8681 decided. The refusal
text now names two ways out that work: turn the stock square to the axes,
or give this setup its own stock.

**Why.** The turn of a round bar about its own axis leaves the same solid.
The refusal of #8681 for a taken-over bar turned 30 degrees about Z, after
an edit of the bar in the setup before, refused a solid the grid can cut
exactly. Its advice, "set the stock again", left the refusal in place.

**Dropped.** The holding box for a bar too (the box rule of #8681 for each
kind of stock). It is the larger change of behaviour: each taken-over
oblique bar, a tilted one included, would no longer be refused, and the
NC check would read a box round a round bar, so a rapid in a corner the
bar does not fill would be named as in stock. Reading the upright bar as
unturned keeps every refusal for a bar that really stands off the axes,
and the check reads the real bar.

**Cost to change later.** Small: one early arm in `sim_frame`
(`crates/app/src/stock_follow.rs`) and the `upright` helper. The pins are
`an_upright_bar_turned_about_its_axis_is_unturned` (lib) and
`old_copy_9650_bar_turned_about_its_axis_is_the_same_bar` and
`old_copy_8681_bar_tilted_off_axis_has_no_bound` (`setup_stock_source`).
