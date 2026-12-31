## #10320 - a hole pattern on the stock top follows it

**What was decided.** A hole pattern added with no typed top (MCP
`add_hole_pattern` without `top`, and the Stock page's form) stores a link on
the operation (`OperationMeta::stock_top`, the optional project key
`stock_top`): the hole depth, and for a through hole that reached the stock
bottom how far past it the floor stood. The spot drill has its own. `SetStock`
then moves each hole of such an operation whose entry is on the top of the old
stock box and whose floor is where the link puts it: the entry to the new top,
the floor with it (a through hole: with the new bottom, as far past it as
before), and the fixed bottom of the spot drill.

The top and the bottom are read from the stock entity's box, the same read that
`add_hole_pattern` starts the holes from, so a setup that is turned or flipped
with its own block follows that block. An operation whose places were given
before a turn and wait for a new pick (#8412) is left as it is. It is the same undo step. The operation reads Stale.
The check is that of #8281: what is no longer on the old point stays.

**Why.** #3195 starts each hole on the stock top. Stored as numbers, the holes
were drilled too deep or too shallow by the change in thickness, with no word.

**Dropped.**
- Keeping the depth of a through hole. A thicker board would leave it short of
  the bottom in a job that looks followed.
- A link on each `Hole`: a new field on a type that many places build.
- Storing the pattern recipe (also dropped by #3195): XY stays as made, so
  only the heights need the link.
- A warning at Generate instead of moving. It leaves the user to add the
  pattern again.
- A project version step. The key is additive: a file without it opens with
  fixed holes. An older CamCraft keeps the stored heights and drops the key
  when it saves.

**Not covered.**
- A pattern added in a setup that takes what an earlier setup leaves is not
  linked, and a linked one does not move while its setup reads carried stock
  (#8281 does the same for the work zero).
- `UpdateModel` (a from-model stock rewritten by a re-import), a change of the
  stock source, a setup link and `DeleteSetup` do not move holes. `MoveModel`
  and an alignment carry the holes with the part as before (#8412).
- `face_to_size` with a stock size keeps the holes, as it keeps program Z.
- A pasted or duplicated operation is not linked.
- A hole that was moved in X or Y by hand and still has the top and the depth
  keeps following. A spot drill has one bottom: when some of its holes follow, the
  bottom moves for all of them.
- Projects made before this change stay as they are.

**Cost to change later.** Small: one optional field and one module
(`hole_stock_top`).
