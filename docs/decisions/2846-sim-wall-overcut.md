## #2846 - The program-gate sim judges wall cells on a finer local lattice

**Decided:** the program gate's column verdict (`deviate`) is followed, on
the plain one-frame column grid, by `stock_sim::refine_walls`. Each clean
column whose cell holds a part wall (the #299 slack absolved it, or the
part top steps by more than one cell to one of its eight neighbours, or
ends there) is cut again on a sub-lattice of that one cell, with the
program moves whose tool can reach the cell, and judged by the same
`deviate` law, slack included. A convicted sub-column convicts the column
at the sub-lattice's worst depth. The sub-cell is `2 * tol`, at most 32
sub-cells along each cell edge, so a cut more than `3 * tol` past a wall
always holds a sub-column centre beyond the slack. A program that needs
more than 4 000 000 (cell, move) pairs or 2^29 sub-cell cuts is refused by
name (`WALL_REFINE_REFUSAL`), never passed.

**Why:** the issue named two options: a finer local lattice near the part
walls, or a judge on the swept tool's wall distance. The finer lattice
reuses the tool atoms and the `deviate` law that the gate already trusts,
so the refinement cannot disagree with the coarse verdict on what a gouge
is; it only reads more places. Its starting block is the stock top and it
replays only the given moves, so a left-out move (a drill's flute, an
electrode) can only hide a cut, never invent one. Reading: at d 0.05 mm on
`Milling-test.step` the gate counted 0 gouge cells before and now names a
gouge (`bore_facet_sagitta`); d 0 stays clean.

**Dropped:** a judge on the swept tool's distance to the wall facets. It
needs an exact distance from each tool atom (flat, ball, bull, cone) along
each move to the mesh, a second geometry law beside `deviate` that could
disagree with it, and more new code. Dropped also: a finer lattice for the
whole grid (cost grows with the square of the refinement everywhere, not
only along walls). The refinement runs only on the plain column grid: a
carried or spanned body holds no moves in its own frame, so those keep the
old reading.

**Cost to change:** the refinement is one module
(`crates/sim/src/stock_sim/wall_refine.rs`) and one call in
`crates/app/src/stock_sim.rs`. A swept-distance judge can replace it later
behind the same call; the pins in `crates/sim/tests/gouge_laws/wall_refine.rs`
and `crates/app/tests/bore_facet_sagitta.rs` stay.
