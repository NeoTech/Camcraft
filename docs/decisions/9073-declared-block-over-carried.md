## #9073 - A declared block that is taller than the carried stock is present

**Decided.** Where a setup takes the stock of an earlier setup and declares a
taller block, the grid of the program ahead starts at the declared top. Only
the operations ahead in that setup cut it. Verify's prior, its sure form and
the rest mask read the same grid. Beside a declared block that is smaller in
XY, the carried block stands uncut. Each operation of such a setup reads Stale
one time, and its stamp holds the declared block.

**Why.** The setup is judged against the declared block. The carried grid
starts at the carried top, so it read the declared material over that top as
cut away, and a holder went through it with no finding. One change at the
source of the grid covers each reader of `verify_prior`, so no reader needs
its own test of the top.

**The user reads the reason.** The path of each operation of such a setup has a
note: the two setups, how much taller the declared block is, and that the cuts
of the earlier setups do not count as air. A job with such cuts can be refused
also for material below the carried top, and for a block that is taller by a
rounding only. The slack stays at 1e-6 mm; the note says what to correct.

An operation ahead that surely removed nothing (a probe, an undercut head) is
left out of the grid, as in the carried grid.

**Dropped.**

- A larger slack for the height: it would let a real layer of declared
  material pass with no word.

- A Z term in `distrust_prior`: it removes the grid. Then the cuts of the same
  setup give no credit, and a job after a face or a drill in that setup is
  refused although it is clear. The refusal of a Face under the stock bottom
  (#8825) also reads that flag.
- A test of the top in `verify_bodies_with_prior` only: the other readers of
  the grid (the levels, the drill reach, the thread entry, the rest mask) keep
  the fault.
- Credit for the cuts of the earlier setups in the declared block: they were
  made in a different block.

**Cost to change later.** Low: one module (`rest::declared_over`) and one salt.
The grid of such a setup is not in the carried-grid store, so each generation
cuts it again.
