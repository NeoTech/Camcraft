# A path beside a setup's own block is judged against the stock that stands there (#9175)

**Decision.** The post gate has a new clause, `operation::standing_path`. For a
setup with its own stock in the same hold, it takes the stock that the setups before
leave outside the own block, lets the operations of the setup cut it in program order,
and judges each move against what the moves before it left:

- a rapid may take nothing away, and a probe only in the touch itself;
- a feed may take stock away up to the top that the operation states (its Top Z), or
  up to the top of the own block, whichever is higher;
- the shank and the holder may touch no column that stands.

The first move that breaks a rule holds the post. The message names the operation, the
move, the height of the stock that stands, and the way out.

**Why at the post.** The clause reads the paths as they are cached. So a file that was
saved before this change is held too, with no new generation and no new stamp.

**Why by columns.** One box round the two stocks refuses a correct operation after a
Face that took the stock down. The cut is the one of the program simulation, so a move
back over an own cut meets nothing.

**A feed and the stated top.** A Face with Top Z on the standing stock is the correct
way to take it down, and it posts. Without that Top Z the operation plans one level
from the own block's top, and would take 44 mm in one cut. That is held.

**An own block from a model.** The program simulation refuses the clip to it, and the
post had only a "not judged" note. The clause needs the stock outside the block only,
so it reads the stock before that clip. An operation before the setup that the
simulation cannot cut (tilted, rotary) leaves its material standing: more stock, never
less. The stock goes through each setup between, also one with no operation that can be
read, and only a new block ends what was before it.

**A setup that takes what the clipped setup leaves.** Its own block is not used, so the
clause reads the block where its stock begins, turned into its hold. That stock can go past a
setup in one carry (#8830), and then past the block of it too. Stock of an earlier
setup can then stand over that block too. A body that is read again on a new axis can be
a cell and a half too large. Thus two cells round and over the block are not read as stock
of an earlier setup, and one more round a block with no closed form.

**Each tool as the simulation cuts it.** A counterbore cuts two passes, so its ring stays.
A thread is cut by its core and met by its full radius.

**Half a column.** The cut law reads column centres. Where no own cut is near, a flat
edge that covers a part of a standing column meets it. Beside an own cut only the
centres are read, so an overlap below half a column (1/16 of the tool radius on small
stock) with the wall of an own cut is not seen. The same holds round a block from a model
or a lying bar, whose edge is known by columns only. On a large stock a small tool can go
between the centres. Such a tool meets each column that it covers in part, until a move
as low covered that column before.

**A slope** is read where the tool is over the column, not at the lowest point of the move.

**Held, because it cannot be judged.** A tilted tool that comes to a standing column:
each 2 mm of the tool is read at its lowest height over the strip that it sweeps, so a miss
by less than about that is held. A tool that turns in a move is read at the poses between. A tilted path away from that stock posts. A rotary path below the
standing top is held, because the stock turns with the part. The lowest point is the one of
the whole tool: a tool on its side has its holder under its tip.

**Not covered.**
- Turning operations, and a stock that a turning operation left. The simulation names
  both as not judged. A turning operation before a new block does not count.
- What a touch of a probe meets.
- Jets, torches, wires and sinker electrodes.
- A model as the own block, all inside an uncut block of the setup before: #8911 says
  that the model is then what stands.
- The way to the first point of an operation (#9164).

**Dropped.**
- To refuse at generation: the stock depends on the setups before, so each edit there
  would make the paths of this setup stale.
- A new gate kind: the kind `carried_stock` already says that a path meets stock of an
  earlier setup, and the names are a contract with clients.

**Cost to change later.** Small. The columns are in `camcraft-sim`
(`stock_sim::standing_rim`), the rules in one file of `camcraft-app`.
