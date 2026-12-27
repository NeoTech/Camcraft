## #9299 - A block that only a later pattern folder shows stands from the start of the program

**Decided:** The one list of places of other folders (`rest/others.rs`, #9280) also has the places of the operations that come later in the same setup (`shown_later`). The law of the rapids at each copy, the stock that a copy inside the edge sees (`rest/copies.rs`) and the two stamps read that list.

- Only the place counts. What a later operation cuts is not gone yet, so it gives no credit. A drill in no folder that hops where the slot of copy 3 comes later is held. With the slot ahead it posts.
- A later operation counts without a path. Its folder has the places already. So the first Generate of a new program gives the final verdict, in each order of Generate. A program that has an operation with no path is not posted.
- A suppressed operation, a suppressed folder and an operation in no folder show no place.
- The stamp of an operation has the later places where it is not cut itself. A program with no such place keeps its stamps.
- Where the stock is a box of the setup's own, a later place that is shorter away than the box is wide is on the first block. It is left out of the list for all readers and stamps. So a usual later folder on one plate makes no operation out of date. For a round stock, a stock from a model and a carried stock the stamp has no such proof: a later folder makes the operations before it Stale one time.
- `status_of` always reads the pattern folders (`rest::as_posted`). A member of a folder is planned first as if it were in no folder. A Pocket with rest machining asked in that state for the status of the operations ahead, and a fresh one read Stale. The status is the one of the path that the program posts.
- The limit counts now the places that can have a block of their own. It is 1280 blocks: 1024 for the places and 256 for the first block and the copies of the operation. Before, a grid of 1,600 small pockets on one plate refused each low rapid past the edge. A later folder would have brought that refusal to operations that had none. The proof for a place on the first block is short. When the places and the facets of the stock are together more than 4,000,000, the old limit applies.

**Why:** the Prime Directive. The drill went at rapid 18 mm deep into a block that a later slot shows, and the program posted.

**Considered and dropped:**

- To ask for a path of the later operation, as for one ahead. The drill is then clear at its first Generate and Stale after the slot.
- To change the list of the rapid law only. The stock inside the edge has its own reader, and the two must know the same blocks (#9280).

**Limits:**

- A block that only a folder of a later setup shows is not known. A run proved that such a job posts (#9356).
- A feed is not read in such a block (#3013, #9342).
- The first traverse, from an unknown X/Y to the start of a path, does not know a block that stands higher than the first one (#9377).
- After an earlier setup that cut the stock, each place that is not proved to be on the first part counts as a block. With more than 1024 places no proof is asked there, so all of them count. A clear low rapid past the first block can then be held, also when each place is on the first part: for example a drill in Setup2 before a folder of 1,600 small pockets on one plate. This is on the safe side, and it was not so before this change. A [pre-read](https://github.com/NeoTech/Camcraft/pull/9387#issuecomment-8114713125) found it.
- After such a cut, a usual later folder on the same part can have no proof, for example when the cut left two legs. A copy of the operation then gets no credit for the cuts of the earlier setup, and a clear drill can be refused. This is on the safe side too.

**Cost to change later:** one function and one part of the stamp. No stored field and no file format changes.
