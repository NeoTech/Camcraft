## #9318 - Catch uncut sub-step cores inside a lateral rapid's capsule

**Decided.** `verify::rapids::rapids_in_stock` keeps its fast march of stations
and rings. A lateral rapid below the stock top that passes the march is read a
second time: `verify/rapids_capsule.rs` divides the area that the tool sweeps
into squares, and drops each square that one earlier cut clears as a whole. A
core that is left gives `Warning::RapidInStock`, and the post is refused.

**Why.** The march has a step of one eighth of the tool radius. In a `Circular`
pocket a link between two rings, at a Retract under the stock, can go over a core
that is thinner than that step. The two jobs of the issue posted such a rapid. A
repair in the law finds it for each operation, not for `Circular` only.

**Details.**

- **Slack.** An arc is kept as chords, and a posted point is rounded. So two
  passes that touch can read as a hair of stock between them. A cut counts as one
  gouge tolerance wider in this read only. At a tolerance of 0.01 mm a core has to
  be wider than about 0.05 mm to be found. The march does not change.
- **Rim.** The tool is 0.02 mm narrower than its own cut in this read. So a square
  over the rim of the rapid was dropped only at almost the smallest size, and a
  clean rapid back through its own slot of 500 mm was held at the limit of work.
  Only the part of the square that the tool sweeps counts. A cut whose centre
  line runs along that piece of the rapid clears it at each size of the square.
  Such a rapid now needs one square for a slot cut in one feed, at each length.
- **Limit of work.** A rapid that needs too many squares is held. A read that did
  not end proves nothing, so it must not pass. The limit is 262,144 squares and
  2,048 more for each millimetre of the rapid, and never more than 4,194,304. A
  seam between two passes and a wall of the part at the rim need small squares
  along their whole length: about 300 to 700 for each millimetre in the tests.
- **Open air.** The stock can be a round bar, a ring or a casting with a bay. A
  square outside the stock with no edge of its outline in it is air and is
  dropped. A rapid that starts in air and meets no edge is clean at once. Without
  this, 60 mm2 of air used up the limit of work, and a clean rapid was held.
- **Cancel.** The read asks for the stop flag at each 256 squares. A job that is
  stopped is refused as a whole, so its result is never used as clean.
- **One cut decides for a square.** It is the highest one that reaches the square
  under the tool. The part islands get smaller as Z rises, so a deeper cut
  cannot clear what this one leaves.
- **The later reads of a modeled part do not clear the core again.** A test pins
  this at three Retract heights.
- **Stamp.** A path from before this change can have a clean verdict in its
  cache, and the post reads that verdict. `operation/stamp_9318.rs` makes such an
  operation stale one time. A drill whose rapids stay at or over the stock top
  keeps its stamp, and so do the radial, rotary and revolve modes. The kinds with
  a law of their own (probe, plasma, waterjet, laser, center punch, wire, sinker)
  keep it too: they never reach this law. Each other
  operation that cuts under the stock top is stale. Clearance and Retract are no
  lower limit for a sideways rapid: a hop past a tab, the start of a helix and a
  3D link go under them. If a height or the stock can not be read, the operation
  is stale.
- **Saved examples.** 42 stamps in 18 example projects are renewed. For each one,
  the old stamp is the digest without this salt, so nothing else changed. The
  paths and the programs are the same, and each example generates again with no
  new finding. Five pinned stamps in three tests are renewed too.

**Limit for the user.** The law reads the stock top of the setup. After a face
cut, a Retract between the faced top and the raw top is held where a thin core is
left. `main` holds a wide core there too. The remedy is a Retract at the raw top
or higher.

**Limit at a round stock.** The second read uses the outline of the stock's mesh.
The sliver between a side of that mesh and the true circle (#9289, 0.24 mm at a
diameter of 100 mm) is read by the march only.

**Measured.** Random jobs, the law before this change against this one (before
the rule for open air, which only drops squares without stock):

| Jobs | Clean before, held now | Held before, clean now |
|---|---|---|
| 3431 pockets | 0 | 0 |
| 6250 jobs (4376 Circular, 1874 Pocket) | 4, with 6 rapids | 0 |

Each of the 6 rapids goes through a real core, 0.113 to 0.200 mm past the edge of
the cut. The generation time did not change by more than 0.05 s.

**Considered and dropped.**

- More rings and stations in the march. The work rises for each rapid of each
  operation, also over a clean floor, and a thinner core still falls between them.
- Only a higher link in `Circular`. The second job of the issue has a Retract that
  the user set, and other operations have thin ribs too.
- No slack. Two passes that touch then read as a core, and correct jobs are held.
- A pass at the limit of work. It is a silent answer that nobody proved.
- Only a higher limit of work for the long slot. The work then rises with the
  length for the most usual rapid of all, and the next length is held again.
- A new stamp for each operation. It makes work stale that has no such rapid.
- A stamp for operations with Retract or Clearance under the stock top only. It
  misses the sideways rapids that go under the two planes.

**Cost to change.** Small: one module in `sim`, one call in `rapids.rs`, one
helper on `CutIndex` and one stamp module.
