## #10160 - The reach of an earlier cut is one box for each run of its moves

**Decided:** The proof that a copy of a pattern folder stands on the first part takes away all that a cut of an earlier setup can reach, where the columns cannot follow that cut (`rest/reach_box.rs`, read by `rest/cut_reading.rs`). For an upright tool this is now one box for each traverse at rapid, and one box for each run of moves between the traverses. Before, it was one box round all moves of the operation.

- It holds for each upright cut that is read by its reach: a reamer, a tap, a thread mill, a counterbore, a centre drill, a boring bar, a form mill, and a cutter with a head that is wider than its neck, as a T-slot cutter.
- The path of a Slot Undercut has no traverse, so a T-slot, keyseat, dovetail or lollipop cutter still has one box at each place. Its jobs do not change.
- Each move is whole in one box, with the tool, its holder and a margin of 1 mm round it. So the boxes together have at least all that the tool cuts. A control can run a rapid one axis after the other. That way is in the box of the two ends of the rapid too.
- Only a rapid that moves sideways parts two runs. A feed from one hole to the next can cut on its way, so it joins them.
- The one box stays for a tool that leans, also on one move only: it can point further between two moves than in each of them. It stays for a path with a gap between two moves, because the way over the gap is not known.
- An operation has at most 1024 boxes at all its places. With more, it has the one box at each place, as before.

**What was refused and passes now:** Setup1 makes four holes near the corners, through a block of 100 x 40 x 30, with a reamer, a tap or a thread mill. Setup2 has a slot with a copy 30 beside, and a low rapid along Y-35. The stock of Setup2 is carried or its own. The one box round the four holes had the whole block in it, so nothing was left for the proof, and the rapid was held. The block is 40 wide and its middle stands, so a second block cannot stand 30 beside it.

**What stays refused:** the same job with the copy 45 beside, with the block cut to 20 wide before, or with two rows of holes from end to end.

**Considered and dropped:**

- To follow the reamer and the tap by the columns. They take these tools thinner than they are. The part would then be larger than it is, and a copy on a second block could pass as one on the first.
- To leave out a traverse that is over the stock. Its box takes nothing there, so this only adds a rule.

**Replaces:** two statements in the decision of #9809. One is the limit that one box goes round all that such an operation reaches. The other is that a job with a carried stock, which these readings held, stays held: the job above posts with a carried stock too.

**Limits:**

- Holes so near to each other that their boxes, with the holder, cover the block still leave no proof. The way out is an R plane or a Retract over the block.
- The strips that fill a box have round ends. They go past its two short sides by half the width of a strip: 10 mm, or more where the box is wider than 320 mm. The one box had such ends too, but a small box can have them on another side of the part. So a proof can be lost in a rare job, and that job is then held. That is the safe side.
- The narrow strip, the second block that was faced behind an own stock, and the feed and the plunge over a faced second block stay held. They are open in #10160.
- There is no new word in the stamp. A saved path that posts stays as it is. A saved path that is held posts after it is generated again.

**Cost to change later:** two functions in `rest/reach_box.rs` and their one call. No stored field and no file format changes.
