## #9399 - An open model that a continued setup declares holds the post

**Decided.** `setup_stock_open` (#9328) also reads the model that a setup declares
beside the stock that it takes from the setup before. It reads the setup of the
operation, and each setup that this stock passes on its way there, with or without
an operation. The test of the mesh is the same: `pick::winding::open_at`. The line
names the setup and the model.

**Why.** The checks of a declared stock read its surfaces by column
(`stock_sim::declared_layers`). In an open sheet with two sides, each wall is there
in the two directions. The two cancel at each edge, so the sheet counts as a closed
shell, and it has no surface under its gap. A holder then fed through the block and
the job posted with no finding.

**Considered and dropped.**

- To move such a shell to the open facets in `declared_shells`. It is not enough:
  `declared_walls` counts the walls round a column with their directions, and there
  the two sides cancel too.
- To hold only a sheet with two sides. An open sheet with one side is read on the
  strict side today, and its job is refused where the tool meets the block. One rule
  for each open mesh is simpler, and it is the rule of #9328 for an own stock.
- A second walk through the setups. `setup_stock_between` has the walk from each
  origin of the stock, also past an old copy (#9226). It is used here (`passed`).

- To say the holder before the gap. The post reads the gate before the findings of
  the paths, and the gap is the cause: the user repairs the mesh first. The path
  still names the holder. The rows of #9245 with an open mesh now accept the two
  refusals, and they still need the holder on the path.

**Known limits.**

- Refused more than necessary: an open declared model posts no more, also when no
  tool comes near it, and also when it has one side only. The way round is in the
  line: a repaired mesh, or a box or a cylinder as the stock.
- The limits of `open_at` in `9328-open-own-stock.md` apply here too.

**Cost to change later.** Small: one function in the clause.
