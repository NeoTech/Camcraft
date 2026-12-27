## #9330 - A first rapid on the top of a carried stock is held

**Decided.** The live first-traverse law holds a start that is at the top of the
stock that a setup takes from the one before it, or less than 0.002 mm over it.
This is the rule of #9272 for a chain of setups in which no setup has "Its own
stock". A start 0.01 mm over the top posts.

**Why.** #9272 already held a carry behind a setup with its own stock. A chain that
only carries was free, so the same "what Setup1 leaves" had two rules.

A start on the top of the block in a job with one setup still posts. There the user
sets the clearance on the block that the same setup shows. A carried stock is what
an earlier setup left, and the operation does not show it.

**Details.**

- The carried stock is read in addition to the standing stock, not in place of it.
  Setup2 can have an own block of 25 in a standing stock of 19.5, and Setup3 takes
  that block.
- Two readings. The uncut carried block comes first. No cut makes it higher, so no
  finding on it is final, and the cuts are not simulated. On a finding, the body
  that the setup is entered with is read, and only its finding counts. So a stock
  that Setup1 faced from 60 to 58 does not hold a start at 60.
- The body is a grid that is read at the middle of each cell, so an edge or a round
  side that slants over a cell stands higher than the reading (up to 0.29 mm in the
  rows of the review, with a mill of 12 mm). The uncut block alone is judged after a
  tilted turn, for a round stock that is on its side or is turned on it, and for a
  model stock that is not a box.
- A wall that a cut left can stand up to half a cell past the box of the cells. A
  rotary kind reads the sides, and after a quarter turn a side can be the face that
  Setup1 cut. So this law moves the four sides out by half a cell, inside the uncut
  block. The top is not moved. The price: a clear rotary start can be held up to
  half a cell over the stock. A 3+2 plane does not need this: on a turned part it is
  refused at Generate, and with no turn a column that is cut through still counts,
  so the box keeps its uncut sides.
- After a quarter turn the top and the bottom of the body are sides that Setup1 can
  have cut. A corner between two such walls is then a ridge that stands between two
  rays: a square on its corner had no finding at its exact top, with a mill of 12 mm
  and 44 cells (found in the pre-read of `uma-tbacon`). So after such a turn the top
  and the bottom are those of the uncut block. The price: where Setup1 cut the whole
  side that is now up, a clear start is held up to the old top.
- A body that cannot be read keeps its uncut block: too much stock is the safe side.
- The rest chain does not stop in a setup that only a probe runs in. The block of
  that setup stands uncut, so it is read as it is. When no operation runs in an
  earlier setup, the program starts in this one, and it is judged as a job with one
  setup.
- A block that the setup declares over the carried stock is not read as carried. A
  start on its top is judged as before, if it is higher than the carried one. Where
  the two tops are equal, the carried stock is there and the start is held.
- Only the live law changes. No stamp changes, and a path that was generated before
  is held with no new generation.

**Known limits.**

- The law reads the stock as the setup is entered. After a face in Setup2, a later
  operation of Setup2 that starts at the old top is held. The law for a start under
  that top does the same.
- Where the uncut block or its top is judged (above), a start over a stock that an
  earlier setup cut there is held up to the old top. That is the safe side.
- A slope or a round side that a *cut* of an earlier setup made is still read at the
  middle of the cells where the part is not turned. The top can then read too low,
  for this law and for the one of a start under the top. #9351 is about the readers
  of that body.
- Half a cell is enough for a wall along an axis. Where two cuts leave a corner that
  is sharp in the plan view, the cells can end more than half a cell before its tip,
  so a rotary kind can still read that tip too short.
- A block that is only probed is read as the box round it. For a round bar and a
  rotary operation that is the corner of the box, which is over the bar: a clear
  start can be held.

**Considered and dropped.**

- The carried stock only when no other stock stands. It lets a start on the higher
  carried block pass (the case of 25 over 19.5).
- The uncut block alone. It is cheaper, and it refuses a clear start over a stock
  that an earlier setup faced.
- The same step for a job with one setup. That is a different rule and a choice of
  the user.

**Cost to change.** Small: one module, `operation/carried_top.rs`, one function in
`operation/standing_top.rs`, and the two reads in `operation/on_standing_top.rs`.
