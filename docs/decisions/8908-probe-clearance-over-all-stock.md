# The setup probe goes over all the stock that stands (#8908)

**Decision.** The probe of "Probe work offset" goes down and across over all the stock
that stands in its setup.

- Over the stock that it touches (the own block, or the carried stock at the probe
  point) it keeps 25, as before.
- Over higher stock beside that point, a clearance that is over the stock stays as it
  is. Each clearance in that stock, or on it, goes to 25 over it.

Before, stock beside the point was not read. The posted program goes down to the
clearance where the setup before it ended, and then across at that height. So both
rapids could be in that stock.

**Why not 25 over the stock beside, always.** The first version of this change did that,
and it held a good program: a stock of 316, a clearance of 330 that the user set, and a
Z stroke that ends at 336.55. The probe went to 341 and the post was held. `main` posts
Z330, which is 14 over the stock. So now it posts Z330 again.

**"On the stock"** is less than 0.002 mm over it. A program states 0.001 mm or 0.0001 in,
so a height that is nearer than that can post as the height of the stock.

`setup_probe_aim.rs` reads the highest of these as the stock beside:

- the grid of the program simulation (`rest/standing.rs`), all of it;
- the grid of the carried stock, all of it and not only its middle;
- a block that stands round a model. A clip to a stock from a model leaves the model
  as what stands (#8911), so the block round it is in no grid. It is read uncut. When
  the part is turned after that, this block turns with it: no operation cut it away. It
  is gone when a setup in another hold starts on a new block.

A grid reads each column at its middle, so the ridge of a tilted block can stand a little
over the grid. Where the top of the uncut block is no level face, and it is at most four
cells over the grid, the top of the block is taken.

**The post states that height too.** Each post gets the `ClearancePlane` of the section.
That plane was from the heights of the operation and not from the path. Eight mill posts
write this probe, and each other one refuses it. With a clearance of 5 and a path at 75:

| Post | First Z of the probe on `main` |
|---|---|
| Fanuc, Doosan DNM | `G43 H01 Z5.`, then the start of the path |
| Siemens 840D, Mazak, Mach4 | the start of the path |
| Tormach PathPilot, LinuxCNC | machine zero, then the start of the path |
| Haas | machine zero, then across, then the start of the path |

So on Fanuc and Doosan DNM the path alone changed nothing in the first rapid.
`posted_heights` (`commands/setup_probe.rs`) states the start of the path of the setup
probe. Each other operation has the heights that it had. The setup sheet prints the same
height when the path is current.

The touch point, and so the height that the work offset gets, does not change.

**New holds.** Some programs that posted before are held now, and each of them had a rapid
in the stock or on it: the clearance is in the stock beside, and 25 over that stock is
past the Z stroke. The first version of this file said that there is no new hold. That was
false. The message gives the height of the stock and the end of the stroke, and it says to
set a clearance between the two when there is room. The probe does not take less than 25
without the user: how near a rapid goes to a stock is their choice, and `main` too takes
25 over the own block and holds the program when the stroke is too short for that.

**Stamp.** A path from before this change can have its clearance in the stock. Such a
probe reads Stale one time, and the post is held until it is generated again. The stamp
moves when an uncut block on the way of the stock is not under the clearance that the
probe had before. A status query does not simulate, so two things are not known there: how
much a cut took from that block, and the height of a carried stock at the probe point.
For these a probe can read Stale and then get the same path back. Each other probe keeps
its stamp. The block round a model is in the stamp too.

**Dropped.**
- To take the highest block of all setups: blocks that are off the machine would
  raise the probe.
- To refuse the probe beside higher stock: a safe path is known.

**Not in this change.**
- The heights page of the operation shows the clearance that the user set, not the raised
  one. It shows a draft, which has no path yet. The setup sheet and the program are right.
- The read-back plan has the clearance of the operation. Read-back is for the Heidenhain
  Klartext post only, and that post refuses a probe.
- An empty setup before the first operation of the program. The simulation starts
  after it, so its block is not on the machine for the simulation, the rest or the
  probe.
- Each other operation in a setup with a small block of its own. Its clearance is
  from that block, and it can post a rapid in the stock beside it (measured in the
  issue with a Drill). A probe that a user made is one of them.
- The body of the probe on its way down to the touch, against the stock beside it.

**Cost to change later.** Small: one function and one part of the stamp.
