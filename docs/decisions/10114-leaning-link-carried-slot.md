## #10114 - A leaning link in the air of a slot that an earlier setup cut

**Decided.** Law (d7) read a carried stock with no cut of the earlier setups in it, because the columns of a carried stock are sampled at the cell centres and prove no air. So a low link in the air of a slot of Setup1 held the post in Setup2. `PriorPlan::simulate_upright_sure` now has a grid there. It starts each column at the top of a box that holds the uncut stock, and it cuts the columns with the moves of the upright operations ahead, those of the earlier setups turned into this setup. The first reading of law (d7) is on the sure grid of the program ahead where there is one (`sure`, or `setup_sure` when an operation of the setup itself cuts ahead of a carried stock), and on the raw stock where there is none. What it names is read a second time on the new grid, and a rapid stays named only where the two readings name it.

**Replaces** the known limit of #10002 that a cut of an earlier setup is not seen by this law. That limit is gone for an upright cut.

**Why.** The grid can only hold too much metal, never too little:

1. **The moves are turned, not the columns.** A turn about Z keeps a cut as it is, at each angle. The sure law then lowers a cell only where a cut takes all of it.
2. **An upright cut alone counts.** An operation is left out whole when the turn does not leave its tool upright, or when one of its moves leans or turns a rotary axis. A slot from below opens nothing from above.
3. **The two readings each hold all of the metal,** so a rapid that one of them clears is clear. The mesh error of the carried stock is added to the tool in the second one too.
4. **No grid where the path can meet metal that no earlier setup had** (`one_block`): a copy of a pattern folder, or a block that the setup declares over the stock that comes in, in its gaps, or past a side of it.

**Dropped.**

- The carried columns themselves, shrunk by a cell. At an angle that is no quarter turn the shrink has no bound that we can prove for a thin rib.
- The part of a leaning cut that is sure. It needs a shape that the column grid does not have.
- One grid for the two readings. The raw solid knows a channel of the stock that the box over it does not.
- A stamp salt. The change only takes findings away. An operation that was held stays held until it is generated again.

**Known limit that is not on the safe side.** A cut of an earlier setup counts to its exact size, turned exactly as the part is turned. Nothing is added for the error of the second clamping. A link 0.02 mm over the slot floor of Setup1 is clear in Setup2, as it would be in one setup, where the slot and the link share one zero. The faced top of an earlier setup is already read with no such margin. A margin for a new clamping is a choice for all the laws that read a carried stock, and it is not made here.

**Known limits on the safe side: the post is refused.**

- The contour in a pattern folder with more than one place, and a setup with a larger block of its own, are held as before.
- A slot that a leaning or a rotary operation cut in the earlier setup does not count.
- A rapid that is clear only by the raw stock and the grid together stays named.
- At an angle that is no quarter turn, a machine that swings its rotaries on its own way is still refused by the law of #9846, which reads that swing on the raw stock. By its own notes that law knows no cut of an operation ahead, in the same setup too.

The way round for each one: a Retract over the stock.

**Cost to change later.** Low: one function in `crates/app/src/rest/upright_sure.rs`, the second reading in `crates/app/src/operation/rapid_stack_again.rs`, one call in `crates/app/src/operation/rapid_stack.rs`.
