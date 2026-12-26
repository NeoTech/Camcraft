## #8124 - Face: one more row where the picked exit needs it

**Decided.** A Face with a start point and an exit point whose row count ends
the last row on the other side takes one more row, at an even and smaller
stepover, and ends at the exit. A note of the path gives the typed stepover,
the used stepover and the reason. The operation keeps the typed value.

**Why.** An alternating raster ends on the start's side with an even row count
and across from it with an odd one. Until now the generator refused the exit
and the user had to find a stepover with the other parity.

- **Which stepover.** `n` rows over the span `L` (first row to last row) need a
  stepover of at least `L / (n - 1)`. The used one is `L / n`, which lays
  `n + 1` rows. So it is always smaller than the typed one, and the first and
  the last row do not move. A face without a bridged hole is faced over the
  same area.
- **Beside a bridged hole the area changes.** The inner rows move, so the strip
  that the rows leave beside a hole changes too, in both directions. In 30,156
  compared jobs that only the exit point had stopped, 2,192 leave more beside
  the hole than the same job without the exit point, and 5,392 leave less. The
  worst: a 40 x 30 mm plate with a 10 x 8 mm hole, a 6 mm tool, 1.5 mm over the
  low edge and a typed 3 mm leave 31.27 mm^2 in place of 12.13 mm^2. The note
  of the path states the area, as for each Face. Without this change each of
  these jobs was refused.
- **"Nearest smaller" is read as the nearest row count, evenly spaced.** The
  stepovers that lay `n + 1` rows are those from `L / n` up to, but not
  including, `L / (n - 1)`. There is no largest one. Toward the upper end the
  last two rows close up until one of them cuts nothing. The even pitch costs
  the same number of rows and gives each row the same load.
- **Never larger.** One row less has the right parity too, but it needs a
  stepover over the typed one. It is not used.
- **What stays refused, with the text of before.** A face of one row (no
  stepover changes its count), a pitch under the 0.001 mm posting lattice and
  a raster over the pass budget. A second extra row cannot help where one
  cannot: the parity is the same as before, and the first and last row stand
  at the same place. A hole or a "Do not touch" item that takes the last row
  is refused by its own name, as for a typed stepover. A strip between two
  holes that only a new row meets is refused too, and that text now also names
  the exit point as a way out.
- **The typed stepover is judged first.** A stepover wider than the tool clears
  is refused as before (#8127). A smaller used one does not cure it.
- **One place.** `face_raster::reach` decides. The facer and the reading of
  what a bull-nose leaves beside a hole (`face_flat_rest`) both ask it, so the
  note about the rest is about the rows that are cut. The free-edge reading
  (`face_beside::edge_over`) keeps the typed stepover, which is the wider and
  safer margin.
- **Where it is stated.** In the path's notes, so in the MCP answers of
  `generate` and `get_job`, in the Issues card and under the state line of the
  page. The Passes tab also has it below the typed stepover, while the page
  has no edit of any field and the path is current. Suppressed and refused
  operations are asked the same: their state word hides that a path is stale.
  The page does not predict the number: the row count depends on the
  area controls and on the overrun of a bull-nose, which only the generator
  knows. The automatic start and exit were already named on the page (#8123).
- **How it is stated.** In the unit of the document, like the other notes that
  know it, with three decimals of a mm (five of an inch) or as many more as
  tell the two numbers apart. The path keeps the text of its generation; the
  Passes tab gives it in the unit that the page shows now.
- **It does not ask for a look.** The state word stays Up to date. The note is
  one of the quiet ones (`path_notes_known.rs`): the exit is reached as asked,
  the rows only stand closer, and the page shows the used stepover beside the
  typed one. The Issues card and the details of the page still have it. The
  other side of this choice: a typed helix pitch that the generator holds does
  ask for a look, and no line of its page shows the used one. To change it,
  take the text out of that list.
- **No stamp salt.** Only a job that was refused gets new moves. A refused job
  has no stored path, and its failure record clears the stamp of an older one
  (`operation::failure`), so no saved cache can hold moves that differ. A
  project that stored the refusal shows it until the next Generate.
- **V2.** The V2 Face refuses the two picks by name. That does not change.

**Dropped.**
- Changing the typed parameter: an exit that is cleared later would leave a
  stepover that nobody typed.
- Turning the raster by 90 degrees, or a one-way last row: a different cut from
  the one asked for.

**Cost to change later.** Low: the pitch is one function (`one_more_row`).
