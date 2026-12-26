## #9239 - A block that a setup states over the stock that it takes from previous

**Decided.** The clause of #9217 (`setup_stock_stated`, gate kind
`carried_stock`) also reads the block of a setup that takes its stock "from
previous", when the user stated that block.

- Each such setup is read, also one with no operation that the route of the
  simulation leaves out, and one before the setup in which the program starts.
- A lost block is not compared with the setup that states it, and not with a
  setup before it. Those are the setup itself and a later setup whose carry goes
  through it. The clause of #9140 reads that carry.
- The line says that the setup takes the stock "from previous" and states a
  block too. The three corrections stay.
- A carry can turn the part. When the part is turned after a low block clipped
  the stock, the later stock must cover the whole stated block. To cover the
  outline of the low block is not sufficient then: the lost top can stand beside
  that block or under it.

**Why.** A carry adds no material, as a clip adds none. So the stated block is in
no later setup, and the program posted a rapid through it. The clause reads the
document, so no stamp changes and no path reads Stale.

**Considered and dropped.**

- To read only the setups of the route. The route leaves out a setup with no
  operation when the one step gives the same stock, and that is the first row of
  the issue.
- To change the route. The simulation uses it, so stamps and verdicts of other
  documents can change.
- To put the rule in the clause of #9140. That clause walks back from a setup
  that takes its stock "from previous". Here the later setup has its own stock.

**Known limits.**

- A stated block before the first setup that cuts is not read when that setup
  has its own stock: the simulation starts on that own stock. This is the last
  limit of #9217, for a carried setup too.
- A program in which the setup cuts all its additional material away is held
  (the safe side).

**Cost to change later.** Small: one module. If the simulation adds the material
one day, the clause goes away.
