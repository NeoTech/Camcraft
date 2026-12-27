## #9280 - A rapid is also read against a block that only another folder shows

**Decided:** The law of #9281, that reads each rapid of the whole tool at each copy (`operation/rapid_copies.rs`), also takes the places where the operations ahead of the other folders cut (`rest/others.rs`). Each such place that is not proved to be on the first block has a block of its own. Only the first block is known to stand. Each enabled copy of the operation is read against that block too.

- This is so for each operation: with copies, with copy 1 alone, and in no folder. The table of the issue says that a drill at copy 1 alone is correct there. That was wrong: its holder goes through the second block from Y-30 to Y-25. Such a job is refused now.
- That law reads the shank, the holder and the cutter, and a rapid straight down too. So the holder law of #9212 (`operation/rapid_stack.rs`) does not read these blocks a second time, and this change leaves it as it is. A tilted path is read in the same way at its own place: the post writes it at no copy.
- The places come from the same list that #9270 uses for the stock inside the edge of the first block. So the two laws know the same blocks.
- Two such places can be so near that only one of them has a block. Nothing says which one, so the two are read. The first form of this change read only the first one of its list. A copy 4 of the slot then hid the block of copy 3, and the job posted. A [pre-read](https://github.com/NeoTech/Camcraft/pull/9311#issuecomment-8101406517) found it.
- Each cut ahead is taken from the blocks where the program makes it (`rest/cuts_there.rs`), also for an operation in no folder. A drill in no folder that hops in the slot of copy 3 still posts.
- Each operation ahead that is in the program with a path shows its blocks. That is more than the operations that get credit for a cut: a T-slot cutter gets none (`rest/credit.rs`), and an operation in a folder with copy 1 off reads as one that cuts nothing for an operation in no folder (#9101). Their blocks stand all the same. What they cut still counts as standing. This holds for the law of #9270 too, and its part of the stamp has those places.
- After an earlier setup that cut the stock, a place that is proved to be on the part of the first one (`rest::one_part`) shows no block.
- The places are in the stamp of an operation that this law can read, when a different folder has a place that the operation has not. A copy of the other folder that goes on or off then makes the operation out of date. An operation behind such a folder reads Stale one time.
- In a turned setup, or for a tilted tool, a copy can stand higher along the tool than the first block. So the law reads each rapid under the highest of these blocks. The stamp has the places at each height of the tool. It asked first if the tool rides under the first block: a copy of the slot that was switched on left the old path fresh, and it posted. A [pre-read](https://github.com/NeoTech/Camcraft/pull/9311#issuecomment-8102498279) found it.
- An operation in no folder that is read beside such a block has the program ahead in its stamp, from the one writer of #9281 (`rest::one_part::write_ahead`).
- An operation of an earlier setup shows a block at its copies too, also when it cuts air there. A test of #9281 had a trim with a copy 60 mm in front of the block, and a hop at that place that posted. It is held now. The test pins that, and its pitch is 100 mm, where the block is clear of the hop.
- When the program ahead cannot be read, or when more than 1280 blocks can stand (the first one, the copies of the operation and such places, #9299), each low rapid that goes past the first block is refused. The height of the places counts then too: the first form dropped a list that was too long with its heights, so a tilted path beside 1200 higher blocks had no low rapid and posted.

**Why:** the Prime Directive. The drill went at rapid into a second block, 18 mm under its top, and the program posted.

**Considered and dropped:**

- To read only operations that have copies of their own, as the issue asked. A drill in no folder at the same place posted the same crash.
- To keep a second reading of these blocks in the holder law. It had its own list of the cuts ahead. Each row of this change is held without it.
- To read the other places in the order of the copies, the near one first. An own copy further away then still hides the block.

**Limits:**

- A block that only an operation later in the program shows was not known. #9299 repairs this for a later operation of the same setup.
- What an earlier setup cut in the second block counts as standing.
- Where two such places are too near for two blocks, a clear hop can be refused.
- For a stock of unknown shape each such place has a block of its own, so a clear hop can be refused.
- A feed is not read in such a block (#3013).
- For a tilted tool the cuts ahead in such a block count as standing.

**Cost to change later:** one module and one part of the stamp. No stored field and no file format changes.
