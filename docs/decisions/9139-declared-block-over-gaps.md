## #9139 - A declared block over an empty part of the carried stock is present

**Decided.** A round, a model or a turned box does not fill its bounds. Where a
setup takes such a stock and declares a block that is not taller, each column
of the grid is read by itself. Where the declared block stands over the carried
stock, the column starts at the declared top, and only the operations ahead in
that setup cut it. Each other column keeps the cuts of the earlier setups.
Verify's prior and the rest mask read the same grid. The sure form starts from
a full block at the carried top, so it has no gap and does not change. Each
operation of such a setup reads Stale one time, and its stamp holds the two
stocks and the turn. The path has a note that names the two setups.

**Why.** The rule of #9073 reads only the top of the two bounds. With equal
tops, the empty part was read as cut away, and a holder went through declared
material with no finding.

**Details.**

- The gap is made one column wider on each side. A column is read at its
  center, so the edge of a gap can be a part of a column away. This goes past
  the side of the declared block too. Without it, a holder that was 0.1 mm in
  that side covered no column center of the block and was not named. The cost is
  a refusal of a holder that is clear of the side by less than about a column.
- A box that is square to each setup fills its bounds. Nothing is read for it,
  and its grid and its stamp do not change.
- A declared bar inside the carried bar on one axis has no gap. The two are
  compared as true rounds: their facets agree only at a step of 11.25 degrees,
  and a turn of 30 degrees left slivers of 0.24 mm at the rim of 100 mm.
- The section of a lying bar reads each column beside the bar as air. A grid
  that is raised to a declared top drops that section, also in the case of
  #9073.
- The store of the carried grids holds the grid before this rule, so its key
  does not change.

**Dropped.**

- The rule of #9073 for each such setup (start the whole grid at the declared
  top): a job that is correct today would lose the cuts of its earlier setups.
- A stamp that cuts the grid to see if there is a gap: the stamp is read at
  each status read. So a path can read Stale one time with an equal result.

**Known limits.** A slot of a model that is narrower than one column can be
missed. A lying bar that is not inside the carried bar on one axis, and whose
facets do not agree in the two setups, can give a refusal that is not necessary
(the safe side). The aim of a setup probe and the
bounds that a face enters read the carried body itself (#9091).

**Cost to change later.** Low: `stock_sim::DeclaredGaps`,
`rest::declared_past` and one salt.

## #9140 - A block that a middle setup declares holds the post

**Decided.** Setup3 takes the stock of Setup1 through Setup2, and Setup2
declares a block that stands outside that stock. The post is refused, and the
refusal names the three setups and the correction. All sides are compared. A
stock from a model is also read from +Z of the setup that takes it. A setup that
declares the whole block of Setup2 itself is not held: it is judged against its
own declared stock. It is still held when that block goes under the bottom of
the carried stock, seen in that setup: no rule there reads material under the
carried bottom, and a column that was cut through reads as air.

**Why.** The carry starts at the stock of Setup1 and does not have the block of
Setup2. One of the two stocks is wrong, and the document does not say which
one. The document is read at the post, not a cached path, so a block that is
changed later is found too, and no stamp changes.

**Dropped.**

- To carry the block of Setup2 on into Setup3: it makes a second start for the
  carried grid, for its store and for each reader of the origin stock.
- To judge only the operations near the block: an operation of Setup3 that is
  clear of the block is held too. The correction is one edit of a stock.

**Known limit.** A setup in the middle that has its own stock and stays in the
same hold is not read by this check.

**Cost to change later.** Low: one module, `setup_stock_between`, that only
adds a line to the carried-stock problems of the post.
