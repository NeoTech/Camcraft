## #9357 - The block of an earlier setup with no operation gives a note

**Decided.** The program runs nothing in a setup with no operation, so its block does
not hold the post. #9164, #9217 and #9220 stay. But the post is not silent: where a
later setup in the same hold goes under or into that block, the operation gets a
note. The maintainer session decided this on the issue (the comment "a visible note,
no hold"). It is not a `Maintainer:` line, so the user can change it later.

**When.** An earlier setup in the same hold has a stock block and no operation, and:

- the first rapid of an operation comes in at or under the top of that block, inside
  its outline; or
- a later rapid or a probe move, or the shank or holder in one, goes into it.

No other case has a note. A cut into the block has none.

**The text** names the setup, the top of its block and the height of the move. It
says what to do: raise the clearance, or delete the setup or its stock when the block
is not on the machine.

**Where.** In the findings of `verify` (the gate `warnings`), in the answer of each
post (CLI and MCP, kind `empty_setup_block`, `blocks_post: false`), and as a note row
in Issues.

**Details.**

- Only a block that was set in the empty setup counts, or the block of the first
  setup. An unedited copy is no block of its own: it can be old, and the block that
  it was made of is read. Such a copy also takes no other block down.
- A later block that is as wide takes the block down, as in the holding law (#8911).
- A new hold, or another machine, starts on a new block. Nothing before it is read.
- Where a cut is made in the block of the empty setup, because a later setup takes
  its stock, the block is in the program. The two laws read it and hold the post, as
  before. There is no note.
- An empty setup after the first operation of the program was read by the law of the
  first traverse before this change, and still is. It holds the post.
- What cannot be judged gives no note. A path with a rotary or tilted tool is judged
  for its first rapid only.
- The note reads the document. No stamp changes, and no path reads Stale.

**Dropped.**

- To hold the post: it would refuse a job with an unused first setup that posts
  today, and nothing in the program shows that the block is there.
- To put the block into the program simulation: its stock is in the stamps of the
  probes and the rest, so files without this fault would become stale.
- To read each copy in an empty setup: an old copy of a block that is not there any
  more would give a false note.

**Cost to change later.** Small: `operation/empty_block.rs` has the rule and the
text. To make it a hold, `Block::read` in `operation/standing_top.rs` is the switch
for the first traverse, and `operation/standing_way.rs` for the path.
