## #9101 - a pattern folder with copy 1 off cuts nothing at its own place

- **Decided:** the stock that an operation meets has no cut of a folder
  member whose copy 1 is off. One question answers it
  (`pattern_folder::off_their_place`), and these readers ask it: the rest chain
  (`rest::ahead::collect`, so also the drills ahead and the stock that a later
  setup takes over), the block that a vise holds (`held_stock`, with the kept
  answer of the seat check), the incoming stock that the page and the setup
  sheet show (`stock_sim::incoming_body`), and the pre-drilled holes of the
  sheet.
  **Why:** the post writes such a member at the other copies only. Its cached
  path is at copy 1, so it proved air in a wall that stands.
- **Decided:** a reader in the same folder still counts the cut.
  **Why:** the members move together. At each copy the reader meets the cuts
  that they made at that copy.
- **Decided:** a path that was made while copy 1 was on reads Stale, and the
  sentence names the member and the folder.
  **Why:** the first cutting operation ahead is not the cause here, and a
  sentence without the folder sends the user to the wrong operation.
- **Decided:** such a member does not excuse an old stock copy
  (`setup_stock_copy`), and its setup still counts as a step of the program.
  The copy is excused only when the real block comes past it with these members
  and also without them.
  **Why:** the incoming stock leaves the member out and can start on the old
  copy. The rapids and the program simulation go through its setup, and can be
  clipped to the old copy there. The post must hold in the two cases.
- **Decided:** the sheet prints the incoming stock without the cuts of the other
  copies, and one line names the operations that make them.
  **Why:** the other copies can cut the same block, so "uncut" alone is not
  true. A sheet that says only "not known" hides a height that the program has.
- **Dropped:** to count the cut at the other copies as air for a later
  operation. It opens more jobs, and it is not necessary for a safe answer.
- **Dropped:** to take the member out of the verdict and the picture of the
  program simulation (#3013). The verdict then loses the gouge check of that
  member. It needs the moves of the copies, which is a separate change.
- **Cost to change:** small. Remove the question from one reader and a pin of
  #9101 fails.
