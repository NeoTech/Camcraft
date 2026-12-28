## #9347 - A plunge of a tool that does not cut at its centre is read at each copy of a pattern folder

**Decided:** A tool that does not cut at its centre must not feed straight down into solid. The planner and law (d4) read that at the first place of a path only. Now each such feed of a path in a pattern folder is read at each enabled copy too (`operation::plunge_copies`, `sim::verify::plunge_there`). A feed that goes into stock at a copy holds the post. A note and the refusal name the first such copy.

- The kinds are those whose planner refuses such a feed at the first place: Face, 2D Contour, 2D Pocket, Slot, 2D Adaptive, 2D Offset, Circular, Trochoidal Slot, 3D Pocket and 3D Finish. The kind decides, and not the mode of the verify: law (d4) does not read a 2D Contour or a Face at any place.
- The stock is read by its own facets on the lines of law (d4), with no grid. So a thin rib, or an edge that the tool meets by 0.1 mm, is seen.
- A straight feed that leans by less than 30 degrees is a plunge too, as in the planner's law. Such a feed cuts with its side, so only the part of the tool with no edge (half of the radius) is read. Straight down the whole tool is read, as in law (d4).
- A cut ahead at a copy counts, as the issue asks. The planner of a 2D Contour does not count it at the first place: over a slot ahead it still refuses the plunge. That is safe and stays as it is.
- Three things take stock away: the cuts of the path before the feed, the whole path at the copies that the post writes before this one, and the program ahead at this copy (`rest::cuts_there`, #9281).
- The post writes the copies by their number, in each order of the folder. So a path at a lower copy is ahead.
- The mesh error of a stock grows the raw stock, to the side and up, and not what a cut took.
- A block that only an operation of another folder shows is read too, at the places that #9280 and #9299 collect (`rest::places_of_others`). So a path in no folder is read beside such a block, at its own place (#9367). When these places cannot be read, or one of them is on a different level, "all of the path is over the first block" proves nothing, and each such feed is held. The rapids and the plunges share that one condition.
- The first block is not read again at the first place. The planner and the laws there have done it.
- Stock that cannot be read holds each such feed that ends under its top: more than 256 copies near the edge of the block, or a mesh of unknown fidelity.

**Why:** The Prime Directive. A 2D Contour with its first place off the block fed 3 mm straight down into solid at copy 2, and the program posted.

**What is out of date:** Each path in a folder that is posted at more than its own place, and each path beside a block that only another folder shows, with one of these kinds and a tool that does not cut at its centre. It is made again one time (`stamp_9347`). No other stamp moves.

**Considered and dropped:**

- To make the plan again for each copy. One path is posted at all copies, so one plan must fit them all.
- To take a different entry when a copy is in solid. The user chose Plunge, and a changed path at all copies is a surprise. The refusal names the ways out.
- To read the feed on the grid of the rapids (#9281). A rib or an edge that is thinner than a column is not seen there (#9331).
- To close #9367 in a pull request of its own. The merge with #9280 (#9311) gives this reading the blocks of the other folders, so its jobs are right with no more code. Only the stamp, the words of the note and the tests were left.
- To give no credit for the copies before. A job then is held where copy 2 goes down in the kerf of copy 1.

**Limits:** The multi-axis kinds, Chamfer, Deburr and the undercut kinds are not read at a copy. The shank and the holder on a feed at a copy are #9342. A path with an index (A0 B0 at a copy, or each index beside a block of another folder) takes no credit for a cut ahead there, so a clear job can be held. What an operation of the same folder cut at a neighbour copy, and what an earlier setup cut past the first block, count as standing. A slot ahead that is exactly as wide as the tool holds the post: the grid does not prove its rim cut.

**Cost to change later:** two modules and one term in the stamp. No stored field and no file format changes.
