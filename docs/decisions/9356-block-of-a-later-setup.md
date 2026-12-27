## #9356 - A block that only a pattern folder of a later setup shows stands from the start of the program

**Decided:** The list of the later places (`rest/others.rs`, `shown_later`, #9299) goes on through each later setup that carries the stock on. The law of the rapids, the stock that a copy inside the edge sees and the two stamps read that one list. So they know the same blocks.

- The stock gets into a later setup on one of two ways, and each one shows the block. One is the way of the program simulation (`stock_sim::route`). The other goes from setup to setup. The two are not the same for a Setup3 that is turned back into the hold of Setup1 with no picked stock source: the simulation reads one step, a clip, and the stock goes through Setup2. `stock_sim::carry::entry` gives the turn into each setup. The shift of a later folder goes back through these turns into the frame of the operation that is read.
- A setup with a stock of its own ends the way. Its folders show no block to the setups before it.
- As in #9299, only the place counts. The later operation needs no path and gives no credit. A suppressed operation shows no place.
- Where the stock is a box of the setup's own, a later place that is surely on the first block is left out for all readers and stamps. That proof now has the Z extent of the box too: a setup that is turned on its side can have its copies along Z of the first setup.
- A part of a shift that is nearer to 0 than 0.000001 mm after a turn is 0. Without that, the float noise of a turn would put a place off the level of the first one.

**Why:** the Prime Directive. The drill of Setup1 went at rapid into a block that only a slot folder of Setup2 shows, and the program posted.

**Considered and dropped:**

- A second list for the later setups. Each reader would then need the two, and one that forgets it posts a wrong path.
- To follow the way of the simulation only. A test showed that a block of a setup that is turned back was then read as air.
- To read only the setup that comes next. A block can be shown first by the third setup.

**Limits:**

- A carry that is refused gives no turn. The folders after it show no block here.
- The places of a later setup count as if all its blocks stand from the start. A user who loads the parts of Setup2 one at a time gets a hold for a low rapid in Setup1 too. A retract over the stock, or a stock of its own in the later setup, ends the hold.
- For a round stock, a stock from a model and a carried stock there is no proof for a place on the first block. A folder of a later setup makes the operations before it Stale one time, as in #9299.
- A feed is not read in such a block (#3013, #9342).

**Cost to change later:** one function. No stored field and no file format changes.
