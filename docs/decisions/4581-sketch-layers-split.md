## #4581 - Move sketch chains between layers and split a multi-part drawing

**What was decided**

- The two edits are pure functions in `camcraft_geometry::sketch_edit`
  (`move_chains`, `split_parts`). Each gives a new `SketchData` through
  `SketchData::from_parts`. The app commands `MoveChainsToLayer` and
  `SplitSketch` only write the result. The MCP tools are `move_profile_chains`
  and `split_profile`.
- One command makes the layer and moves the chains. A call with no chain
  makes an empty layer.
- A layer move must keep the chains. The move is refused when the same
  primitives do not form the same chains after it (a chain joins geometry on
  the target layer, or repeats it there).
- A split makes one profile for each top-level closed loop. Each loop inside
  it goes with it, on any layer and at any depth (holes, islands in holes).
- A split refuses: primitives that form no chain, an open chain, loops that
  cross or touch, a drawing with one top-level loop.
- The parts keep the coordinates, the units, the join tolerance, the setup and
  the placement of the first profile. The names are `<name> part 1`,
  `<name> part 2`, ordered by X then Y of the start of the top-level loop.
- A recipe profile is refused by the two commands.
- The project format does not change. `SketchDto` already stores the layer
  list and the layer of each primitive.
- Dependent operations are not rewritten. They read Stale through the
  existing stamp, and generation refuses the lost pick by name.

**Why**

- The chains are always the chains of the stored primitives (the contract of
  `SketchData`). An edit that builds through `from_parts` cannot break it.
- Chaining joins ends on the same layer only. A layer move can thus change
  which primitives form a chain. A silent change of the chains is a silent
  change of what is cut, so it is refused.
- A `ChainId` hashes the layer name. A moved chain gets a new id by design.
  An operation that picked the old id must not continue silently on other
  geometry. Stale with a named refusal is the safe result.
- A recipe profile must equal the outline of its recipe when the project
  loads (layer included). An edited recipe profile would refuse its own file.
- The issue text says: "Refuse crossing, ambiguous or unchained loops by name.
  Never silently drop geometry or alter the document on error."

**Considered and dropped**

- Put open chains (marks, text strokes) in the part whose loop contains them.
  This needs a containment test for open chains, which the chaining module
  does not expose. A wrong assignment would move a mark to the wrong part.
  Dropped for now: an open chain refuses the split by name.
- Remap the picks of dependent operations from the old chain id to the new
  one. It rewrites operations inside a sketch command, and a layer pick
  (`sketch_layer:`) changes its meaning anyway. Dropped: the operator picks
  again.
- Keep the first profile and add the parts beside it. Two copies of the same
  contours invite a double cut. Dropped: the split replaces the profile, and
  undo restores it.
- Give each part the import summary of the first drawing. The counts describe
  the file, not a part. Dropped: a part has an empty summary.
- New `PROJECT_VERSION`. Not necessary: no field changes.
- UI actions in this PR. A chain selection for a layer move is a new
  interaction on the Stock page, with its layout test and screenshots.
  Dropped from this PR: a follow-up issue has it (named in the PR body).
- Script verbs. `move_dxf_profile` has none either. Dropped.

**Cost to change later**

- Open chains in a split: add the containment test in `sketch_chains`, then
  remove the `OpenChain` refusal in `split_parts`. One test changes.
- Pick remap: `MoveChainsToLayer::moved()` already gives the old and the new
  id of each chain.
