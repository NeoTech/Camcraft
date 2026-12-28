## #7910 - Even rows, the row direction on the page, and where the depth comes from

**Decision.**

- A Face made as a new one spaces its rows evenly over the band. The ladder lays
  the rows at the stepover and then puts the last row at the edge, so the last
  gap can be a thin sliver. Now the stepover goes down to the one gap that lays
  the same number of rows evenly: the last row ends at the edge and no row is
  added. The stepover never goes up. A single row, a band that is already even
  and a ladder that would change its row count keep the stepover.
- A saved Face keeps its rows and its program. The mark is `even_rows` in the
  project file: written only when on, absent for every earlier Face. An older
  build ignores it. The stamp of a Face follows the row direction and the mark,
  each written only away from its default, so no earlier Face reads out of date.
- The Passes page has "Rows": Automatic, Along X, Along Y. The file already had
  the key. A change of it makes the path read out of date.
- The page says where the depth per pass comes from: "= 0.5 x D", "= 2.000 mm
  for a face mill", "= the cutting length", or "from the tool's Mild steel
  values". It says nothing for a number that the user typed.

**Why.** The page chose the direction in the version that was tried, and the
last row of a face must end at the edge in rows that are evenly cut.

**Dropped.** The rapid entry down to just over the stock (the later version of
the line dropped it too). The extra row that meets an exit pick (a refusal of
main stays).

**Cost to change later.** Low: one motion helper (`FaceParams::evened`) and one
mark in the file.
