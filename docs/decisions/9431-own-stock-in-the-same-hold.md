## #9431 - A setup with its own stock in the same hold shows its blocks to the other setups, and they show theirs to it

**Decided:** A step into a setup that has its own stock in the same hold (`Entry::Clip`) does not end the way of a block. The list of the places outside the chain (`rest/others.rs`, `shown_outside`, before `shown_later`) goes on through it with no turn. This changes one decision of #9356: "a setup with a stock of its own ends the way" is now true only for a different hold, which is a new block.

- It makes no difference if the user picked "Its own stock" or picked nothing. The program simulation does not know the difference: it keeps what stands past the new stock in the two cases.
- The list also has the folders of the setups before the first setup of the chain. A chain starts at a setup with its own stock, so a folder of Setup1 was air for a drill in a later setup of the same hold. A test showed that this job posted too.
- A place of an earlier setup goes through the turns into the frame of the operation. A place of a later one goes back through them, as in #9356.
- A setup on a different machine shows no block. It has a table of its own, and the program simulation refuses that step.
- A new block on the way ends the way, as before.

**Why:** the Prime Directive. In the same hold the part does not move, so all the blocks of a folder are on the table from the start to the end. The drill went at rapid into such a block, and the program posted. "Its own stock" is the default of a new setup in the same hold, so a user gets this job with no pick.

**Considered and dropped:**

- To show the block only where no stock source is picked. Two documents that look the same in the picker would then post differently, and the one with the pick would still post the hit. A user also cannot pick a source that is in use, so a held user would have no direct way out.
- To repair only the later setup. The exchanged job is the same defect.
- To let the chain itself go on through a clip. It would change the stock, the credit and the stamp of each operation after a clip. Only the places are necessary.

**Limits:**

- A stock of its own in the same hold is no longer a way to end a hold. The ways are a retract over the stock, or a different hold.
- A place that is surely on the first block is found from the box of the setup's own stock. If the user makes the stock of the later setup larger than the block that stands there, a second block can be left out by that proof. A run showed it: Setup1 has a block of 100 x 40 mm, Setup3 has a stock of 100 x 60 mm, copy 3 is 40 mm away, and a drill in Setup3 at Y-50 still posts. The code before this change reads no place of an earlier setup there, so this is not new. The proof in `operation/rapid_copies.rs` must change with it, so it has an issue of its own.
- The operations of a document with such a folder become Stale one time where a block of their own is now known. They need a new generation. With all copies on the first block nothing becomes Stale.
- A feed is not read in such a block (#3013, #9342).

**Cost to change later:** one function. No stored field and no file format changes.
