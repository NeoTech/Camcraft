## #9199 - A declared block under the carried stock is present

**Decided.** Where a setup declares a block that goes under the stock that it
takes, each column of the program ahead starts at the underside of the uncut
carried stock, at least. Only the operations ahead in that setup cut it lower.
It is one more case of the gap of #9139 (`stock_sim::DeclaredGaps`): verify's
prior and the rest mask read the same grid, and the path has the same note. Each
operation of such a setup reads Stale one time.

**Why.** A column of the grid holds one top and no bottom. A slot of an earlier
setup is open from the top to the bottom after a side-on turn, and its columns
read as air at each depth. The declared material under the slot was thus not
read, and a holder went into it with no finding.

**Details.**

- The rule has no condition on the turn. Without a turn, an earlier cut that
  goes past the carried bottom was a cut in air, and it does not cut the block
  that is declared later.
- The slack of the two bottoms is 0.00001 mm. A square box over a square box
  that is not deeper changes no grid and no stamp, so a tool that breaks through
  it posts as before.
- The word of the salt of #9139 is a new one. A path made with the old word was
  not judged on the material under a round, a model or a turned box.
- #9140 reads the same law for a stock from a model: a middle block that fills an
  empty part under the model holds the post too.
- The hold of #9140 for a middle block under the carried bottom stays, also when
  the later setup declares that block itself. It is the stricter answer.

**Dropped.**

- A refusal by name for each deeper block: a job whose tool stays over the
  carried bottom is correct and would be held.
- A column with a top and a bottom: a change of the grid type and of each law
  that reads it.

**Known limit.** A hollow inside a carried model is not read: only the highest
and the lowest surface of a column are.

**Cost to change later.** Low: one condition in `DeclaredGaps::of` and one in
`rest::declared_past`.
