## #9220 - A block that the program only probes stands beside the own block of a later setup

**Decision.** The post clause `operation::standing_path` (#9175) also reads the block of
a setup that the program enters before its first cut. A setup probe measures that block
in the same program, so the block is there, uncut. A path of a later setup with its own
stock in the same hold is judged against it.

**Why it was not read.** A probe is no counted cut, and the program simulation starts at
the first cut. So the clause got no stock, or a stock without the probed block. It read
the uncut blocks only where the simulation refuses.

**How.** `standing_way` had a walk from setup to setup for the refused case. The same walk
now starts at the block that the first entered setup stands on. It cuts what the
simulation cuts. The walk is used only when that setup has no counted cut, so each other
job keeps the stock of the simulation.

**The same for an undercut tool.** It takes no column down, so a setup with only such a
cut is read as uncut too: more stock, never less.

**A model as the own block, inside a probed block, is held.** #8911 says that the model
is what stands when nothing cuts the block before it. Here the program touches that block,
so it is there. #9175 still does not hold this case when the program does not enter the
setup of the block.

**Not covered.**
- A setup before with a block and no operation. The program does not show that the block
  is there. #9210 has that decision.
- A setup with only a wire, a torch or a jet: what they leave is not judged (#9175).

**Dropped.**
- To count a probe as a cut in `rest::standing_stock`: the stamps of the setup probes and
  the first traverse read it, so files without this fault would become stale.
- To use the walk for each job: it is a second simulation, and the first one is right
  where the program cuts first.

**Cost to change later.** Small. The rule is one function, `entered_uncut`.
