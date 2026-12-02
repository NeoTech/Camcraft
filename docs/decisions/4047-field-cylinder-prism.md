## #4047 - Field cylinder stock: closed-form prism distance

**Decided.** The field backend builds a cylinder stock with a closed-form
distance (`SdfField::from_prism`, `stock_sim/field_prism.rs`). It does
not seed the band from the mesh. The prism is the convex hull of the
stock's own 32-segment shell, read back from its facets, so the parity
sign and the magnitude describe the same solid. The field's `analytic`
member is now an enum `Analytic { Box, Prism }`. The #633 box and the new
prism share one constructor (`field_box::closed_form`). The turn bake
(`field_turn`) moves the prism with the shell.

**Why.** The mesh seed scan has a per-facet cell budget
(`MAX_CELLS_PER_FACET`). A cap facet of a round over about 1000 cells
across exceeds it, so the field refused a stock that the column builds.
A closed form has no seed scan, so no budget applies. It also stores no
brick: a 4096-cell round needs no band fill of many millions of cells.
The block stock took the same route in #633. Inside the prism the depth
is the nearest face plane (exact for a convex solid). Outside it is the
Euclidean sum of the section distance and the axial distance (exact for
an extrusion). The BFS field under-reported by up to a factor of sqrt(3);
the closed form is exact.

**Dropped.**
- Tessellate the cylinder mesh to the cell (the refusal text asks for
  it). This removes the refusal, but the BFS then stores every band cell
  of both caps: tens of millions of cells for a 2000-cell round, several
  GB and minutes to build.
- An exact circle distance. The field's parity comes from the 32-gon
  mesh. A circle differs from it by up to 0.5 % of the radius (about
  1.2 mm on a 500 mm round), many cells, so sign and magnitude would
  disagree near the rim.
- A half-space-only distance (max of plane offsets). It is exact
  inside but under-reports outside near edges. The exact exterior costs
  one more pass over 32 edges.

**Cost to change.** Low. A different stock primitive with a closed form
adds one `Analytic` arm and its `field_turn` mapping.
