## #9463 - A leaning shank or holder is judged against the real solids

**Decided.** Before the shank and holder laws read the height field, each
leaning cut gets a proof against the closed solids themselves: the part, and
the stock as it is turned into the setup. Where the proof says that the shank
and the holder are clear of the solids over the whole cut, turn included, the
laws (c), (c3), (c4) and (c5) name nothing for that cut. An upright cut is asked
only when a law names it.

**Why.** The 122 findings of the issue are all of law (c4). That law reads the
column of stock over the tip and asks if the shank stands in it. For an upright
tool it does. A leaning shank stands beside that column. The height field has
one top for the stock, so for stock that is turned to an odd angle the empty
corner over the tip is read as material, and the law named a shank that is in
open air. Laws (c), (c3) and (c5) read the same field and can
fail in the same way: they enclose a leaning band in an upright column.

82 of the 122 are for a tool that lies level. Law (c4) stands down for that
pose, but a frame that is turned gives an axis of [-1, 0, 9e-17], and the law
read it as a tool that still points up. It now needs a sine of more than 1e-9.

**Details.**

- The proof only removes a finding. It adds none. Where it cannot decide, the
  laws answer as before.
- It bounds the motion: the distance from the stack to the solid at the middle
  of a piece must be more than the travel of each point of the stack in that
  piece. If not, the piece is cut in two. The limit is 512 pieces for a cut.
- It decides nothing for a rapid, an arc, a rotary word, an open shell, or a
  setup with no solid of the stock.
- The stock is the one that the setup takes, with its turn. A block that the
  user declares in the setup is present too (#9073, #9139). A copy that nobody
  edited is not. A round is read as its box, because its facets are inside the
  true circle.
- The solid is the stock before any cut, so a shank that reaches down into cut
  material gets no proof and the height field decides, as before.
- Leaning cuts are asked first, because the column read is the slow part.

**Considered and dropped.**

- To give each column of the height field its own top. That is correct for the
  top of a turned block, but a column under an overhang stays material, and the
  other laws that read this field would change too.
- To change law (c4) alone, so that it reads the column under the leaned band. The
  corner of the box would still be read as stock by the other three laws.
- To read the box round the turned stock. It is the same air as before.

**Known limits.** The findings for a rapid in the part do not change. A turn
that comes too near to the block to be proved keeps its mid-turn finding.

**Cost to change later.** Small: `stack_clear.rs` in sim, `stack_stock.rs` in
app, and one list in `VerifyContext`.
