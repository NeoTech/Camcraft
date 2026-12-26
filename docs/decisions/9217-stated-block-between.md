## #9217 - A stated own stock that is larger than the stock that is there

**Decided.** The post is held by name (`setup_stock_stated`, gate kind
`carried_stock`) when all of these are true:

- The program enters a setup by a clip: its own stock, in the same hold.
- The user stated that stock, and it stands past the uncut block on which the
  simulation started, or over a lower block that clipped the stock before it.
- A later setup of the program stands on a stock that does not cover the stated
  block: its outline is smaller seen from +Z, or the stated block goes under
  both bottoms. That stock is its own, or the one on which its carry starts.
  For a top that a lower block took away, it is sufficient to cover the outline
  of that lower block.

The line names the setups, the length and the side, and three corrections.

**Why.** A clip only takes material away, so the additional material is in no
later setup, and the program posted a rapid into it. Two statements of the
document do not agree, and the document does not say which one is wrong. The
clause reads the document, so no stamp changes and no path reads Stale.

**Considered and dropped.**

- To add the material in the simulation. The column grid has the size of the
  first block, and a clip can only lower a column. The grid must get wider.
  That is larger work, and it changes the verdict of each such job.
- To compare with the simulated stock. A Face in Setup1 and the same block in
  Setup2 is a usual job, and that comparison holds it.
- To hold a later setup whose block is only lower than the stated block. The
  own stock of a setup ends the material over it, as the clip does.
- To hold a setup that takes what Setup2 leaves. Its paths are judged on the
  whole block of Setup2. A test pins that such a rapid is refused.
- To stack on #9177. The two clauses read different setups and share only
  `setup_stock_copy::missing`.

**Known limits.**

- Setup1 cuts its block down, and Setup2 states the uncut block again. That
  block is not larger than the uncut one, so nothing is held, and the
  simulation has the cut stock there.
- A program in which Setup2 cuts all its additional material away is held.
- A block inside the solid part of a model stock is held when that model does
  not fill its bounds.
- A setup with no operation, before the first setup that cuts, is not read.

**Cost to change later.** Small: one module and one line in the post gate. If
the simulation adds the material one day, the clause goes away.
