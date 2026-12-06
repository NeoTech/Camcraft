## #5873 - The prior-grid rapid check pads by one full cell

**Decided:** `prior_clear` pads the rapid capsule by one full cell (`r + cell`). The stock model stays as it is. `cut_chord` still lowers a column when the disc covers the cell centre.

**Why:** A Face edge that sits just past a cell centre marks that column cut, while stock still stands toward the next centre. A pad of half a cell diagonal does not reach that next centre, so a rapid rim can enter the standing stock and pass. One cell reaches it. The same pad still covers a capsule that meets no cell centre (#2121).

**Considered and dropped:** Lowering only fully covered cells on a verify read. The grid stores a height, not a coverage bit, so that read is not a predicate on the stored height. Changing `cut_chord` would change the stock model, not only the verify read.

**Not fixed:** A ridge whose two neighbouring centres were both lowered is still invisible. A one-cell pad does not see it. The issue names that ridge (about 0.36 mm at a 0.375 mm cell). A later change needs a coverage record, or a different stock read.

**Cost to change later:** A smaller pad, or a coverage bit, changes this one function and its pinning test. Callers of `acquit_traverses_by_prior` stay the same.
