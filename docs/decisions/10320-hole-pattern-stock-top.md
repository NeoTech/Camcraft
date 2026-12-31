## #10320 - a hole pattern on the stock top follows it

**What was decided.** A hole pattern added with no typed top (MCP
`add_hole_pattern` without `top`, and the Stock page's form) stores the hole
depth on the operation (`OperationMeta::stock_top_depth`, the optional project
key `stock_top_depth`), the spot drill its own. `SetStock` then moves each hole
of such an operation that has its entry on the top of the old stock box and
that depth: the entry to the new top, the floor with it, and the fixed bottom
of the spot drill. It is the same undo step. The operation reads Stale.
The check is that of #8281: what is no longer on the old point stays.

**Why.** #3195 starts each hole on the stock top. Stored as numbers, the holes
were drilled too deep or too shallow by the change in thickness, with no word.

**Dropped.**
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
  follows. A spot drill has one bottom: when some of its holes follow, the
  bottom moves for all of them.
- Projects made before this change stay as they are.

**Cost to change later.** Small: one optional field and one module
(`hole_stock_top`).
