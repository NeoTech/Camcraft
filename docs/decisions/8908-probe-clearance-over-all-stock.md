# The setup probe and the stock beside its block (#8908)

**Decision.** The probe of "Probe work offset" keeps 25 over the stock that it touches,
as before. Only a probe that is one plain touch straight down goes higher, and the law of
the first rapid decides when. The post states the height of its path. A raised way down that is not clear any more is refused at the
post, and nothing else is held there by this change.

1. **One plain touch.** Only a path that stands over one place, and whose touches search
   straight down there, is raised, stated or read by this change
   (`operation/probe_plain.rs`, see below). Each other mode of the probe is the one of
   `main`.
2. **When the path is made.** The path at the clearance of the user is made, and the law
   of the first rapid reads it (`first_traverse_live::stock_over`: the same read that
   holds the post, with the mounted post, the stock that stands in the setup and the
   blocks that the pattern folders show beside it). Where it finds more than one top, the
   highest counts. Where
   the law does not hold that path, it is the path of the probe: the one of `main`, byte
   for byte. Where the law holds it under a stock, or on it, the clearance goes to 25
   over the top that the law names, when the Z travel and the Z stroke of the machine
   have room for that, and no block stands in the way down to the touch (below). Else
   the clearance is the one that the user set.
3. **The post states the height of the path.** Each post gets the `ClearancePlane` of the
   section. That plane was from the heights of the operation and not from the path, so on
   Fanuc and Doosan DNM the first height of the probe, `G43 H.. Z<clearance of the
   operation>`, could be under the start of the path. `posted_heights`
   (`commands/setup_probe.rs`) states the start of the path of the setup probe. Each
   other operation has the heights that it had. The setup sheet prints the same height
   when the path is current.

**Which probe is one plain touch.** `operation/probe_plain.rs` is the one home of the
question. The generation asks it for the path that it is about to make, the post for the
path on record. "Straight down" is a move from the clearance at a place of its own.

| Mode | Straight down, at | Touches | Raised |
|---|---|---|---|
| Face, Z- | 1 place | that one | yes |
| Face, X+ X- Y+ Y- | 1 place | 1 to the side | no |
| Edge, X+ X- Y+ Y- | 1 place | 1 to the side | no |
| Corner, four quadrants | 2 places | 2 to the side | no |
| Bore | 1 place, the middle | 4 to the side, from there | no |
| Boss | 4 places | 4 to the side | no |
| Rectangular boss | 4 places | 4 to the side | no |
| Web: a rectangular boss with one size | 2 places | 2 to the side | no |
| Rectangular pocket | 1 place, the middle | 4 to the side, from there | no |
| Slot: a rectangular pocket with one size | 1 place, the middle | 2 to the side, from there | no |

There is no mode for an angle. A pattern folder takes no probe. The target of the plain
touch is the middle of the stock of the setup, whatever target, zero or stylus the
operation has, and that place is the one that is read.

An earlier version raised each mode, and our pre-review found two faults. The generation
read the way at the middle of the stock and the post at the first touch only, so a boss
could go down beside the place that was read. And a boss touches under its top, so a start
that `main` makes too was read as raised, and the post was refused. We did not choose to
read each place: the issue is about the touch on the top of the stock.

**An operation whose mode was edited** has a stale path, and no way out gives it. `main` posts a
file that was changed to call such a path current, so this change must not refuse it for a
raise that never was. The clearance of the operation counts for each mode. Where the path
starts over it, the law of the first rapid is asked for that clearance: when no stock
refuses it, no raise made the path, and it is left alone. When stock refuses it, the way
is read. One kind of such a file stays refused: a path of a clearance of the user, called
current for a mode with a lower clearance that stock refuses, over a block that is in the
way uncut. Its heights are the ones of a raise, so the two can not be told apart, and a
raised path must not post unread.

No stamp moves. A path from before this change never reads Stale because of it.

**Which program posts, and which probe is raised, is the decision of `main`.** The law of
the first rapid (#9164, #9176, #9272, #9330, #9377; `operation/standing_top.rs`,
`on_standing_top.rs`, `carried_top.rs`, `blocks_beside.rs`) refuses each probe that starts under the highest
stock that stands, or on it, on every post. This change reads no stock of its own. It
asks that law, and it raises a probe that is one plain touch only where the law refuses the
clearance of the user. Without that raise the post is refused.

Earlier versions read the stock a second time (the grid of the simulation, the ridge of
a tilted block, a block round a model). That reading found stock where the law finds
none: a model as wide as the block before it takes that block down (#8911), and the
ridge of a tilted block is higher than the top that the law reads. Our pre-review of the
fifth version found two programs that `main` posts and that version refused after the
first generation, because the raised probe and a deep drill after it were past the
length of the Z slide together. Both documents are pins now
(`probe_clearance_law.rs`), and the second reading is gone.

What this change adds to that law: a probe that `main` refuses for a clearance under the
stock, or on it, and that is one plain touch, gets a clearance of 25 over that stock when its path is generated,
where the machine has the room, and then posts.

**A clearance on the stock (#9272).** `main` refuses a start on the top of the stock
that stands, to the rounding of the posted number. The raise follows the law, so such a
clearance goes 25 over the stock too. There is no boundary of its own in this change.

**What the posts write** between the operation before the probe and its first touch, read
from the programs. The setup of the probe has a new work offset, or the one of the setup
before it. #9963 gave the first case another order.

| Post | At a new work offset | In the work offset of the setup before |
|---|---|---|
| Fanuc, Doosan DNM | `G91 G28 Z0`, across at that height, then `G43 H.. Z<start>` | `G43 H.. Z<start>` where the tool is, then across |
| Mazak, Mach4 | `G91 G28 Z0`, across at that height, then down to the start | down to the start where the tool is, then across |
| LinuxCNC, Tormach PathPilot | `G53 G0 Z0`, across at that height, then down to the start | `G53 G0 Z0`, down to the start where the tool is, then across |
| Siemens 840D | refused: it has no lift to a safe Z of the machine (#10000) | down to the start where the tool is, then across |
| Haas | `G53 G0 Z0.`, across at that height, then down to the start | the same |
| Haas on a machine that states no safe retract (LinuxCNC 3-axis) | `G91 G28 Z0`, across at that height, then down to the start | down to the start where the tool is, then across |

LinuxCNC and Tormach PathPilot have these orders with no machine, or on one that states its
safe retract.

**Is the raise still needed, and still right, where the program goes across first?** Yes, in
each case where a probe is raised:

- **Needed.** The law of the first rapid does not know the order of the post. It refuses a
  start under the stock beside the block on every post and at every work offset, also after
  #9963. So without the raise no post gives the program. And the height does carry the tool
  across in the right column of the table: there a lower start is a rapid through the stock.
- **Right.** At a new work offset the whole way after the lift is one line over the touch:
  down to the start, and from there the guarded search to the touch. A higher start moves
  only the point on that line where the rapid ends and the guarded move begins, so the
  rapid ends higher. No move comes at another X or Y, and the touch is the same.
- **One place is read, and it is that line.** Both orders end at the start of the path, over
  the touch. The way down from the start is read as below. A block that stands over the
  start itself stops the raise wherever it is in the setup, so the rapid from the lift down
  to the start is over all that the law and the note of #9357 know.

No post is judged apart by this change. Three tests read this from the real programs:
`no_post_states_a_height_under_the_start_of_the_path`,
`a_probe_in_the_same_offset_goes_down_before_it_goes_across` and
`haas_with_no_stated_safe_retract_goes_down_first_only_in_the_same_offset`.

**Steel does not raise the probe.** The law holds a first rapid under a fixture or under
the machine table too. That is no stock: the clearance stays as the user set it, and the
post refuses it as before.

**The stock that the probe goes over** is the top that the law names in its finding,
and no other. The message of a refusal of the slide or of the stroke names that height.

**A block that no cut makes known (#9357).** Where no operation cuts before the probe in
the program, the block of a setup before it is in no simulation. `main` gives a note for
it at the post and does not hold the program (#9375). The law of the first rapid does
not hold the probe under such a block, so this change does not raise it. Equal to
`main`.

**The way down is clear, or there is no raise** (`operation/probe_way_down.rs`). A raised probe
goes straight down to its touch. The touch is a height that the simulation gives, and
the law can read a block there that the simulation does not have. An example is a block
of 75 in a setup with no operation, whose stock the setup of the probe takes, with the
touch at 20. From 25 over that block the probe would go down into it, and stop with
"PROBE HIT ON POSITIONING". `main` refuses that program, and this change must not post it.

- **A block stands, uncut.** The blocks are the ones of the law: the uncut block that the
  setup takes, also turned or tilted, the blocks that stand round an own stock, and the
  copies of the pattern folders. No cut and no simulated stock takes any of it away here.
- **One thing alone takes material away:** the stock that the user declared for the setup
  of the probe, or for the setup that this stock comes from, over its own outline. The
  user states there what stands at the touch. So a touch on the top of an own block of
  15 is free, with a block of 60 round it. A touch in the own block, where the simulation
  has less, is not. The stock counts only when it is upright in the setup of the probe. A
  copy that nobody edited declares nothing, and the own stock of a setup between takes
  nothing away.
- A block is in the way when it stands over the touch under the ball, or is higher than
  the lower end of the shank, of the holder or of the spindle within its radius. The
  spindle is the one that the machine states (`housing_of`), at the gauge length of the
  probe. A pre-read of this PR found the job: on a Doosan DNM
  the nose of 150 went 23 deep into the stock of the setup before.
- **A spindle that is not stated is never read as clear.** With no machine, or one that
  states no body, no size is assumed: the nose can reach each block of the setup. Its
  height is known from the probe, so each block that stands must end under the nose at the
  end of the search (70 over the tip of our catalog probe), wherever it is. On a machine
  that states only its nose, the nose is read as stated, and each block must end under the
  top of it, because the head above has no stated size. Else there is no raise, and the
  post is refused as on `main`. The review of `d241dc7308` found the hole: before, such a
  raise posted with no word. We did not choose to refuse each raise on such a machine: a
  block that is lower than the nose is clear of a spindle of any width, and that is the job
  of the issue (58 beside a touch at 15). The material that a declared stock takes away is
  not taken off here, so this can only give a raise up.
- **A shank or a holder with a length and no diameter is such a part too** (pre-read of
  `2dd3ffa914`): nothing may stand over its lower end, wherever it is.
- **Nothing is sampled** (`operation/probe_way_parts.rs`). What a block has over the lower end
  of a part is laid down in the plan view, and its exact distance from the axis is compared
  with the radius (and 1 % more). Before, a round was read at 40 rings and 256 rays, and a
  block of 1.7 mm between two rings was not seen. Where a declared stock takes a block away,
  it must have all of the block that the part reaches: an edge of its outline in there, also
  that of an inner step, stops the raise.
- **Only a probe of the stock is raised.** A probe that the user pointed at a part can stand
  beside a part that is no block of the setup, and the way down reads blocks only.
- A block of a setup that no operation cuts (#9357) counts too, over the touch and at the
  height that the probe is raised to. `main` gives only a note for it, but it refuses the
  program for another block, and a raise must not end in contact.
- What cannot be read is not clear. A read that a cancel cut short is a cancel.

This gives up raises, and no program of `main`: where a cut did take the metal away, or an
own stock between did, the clearance stays and the post is refused as before. An earlier
version took material away for each of these. It read a copy that nobody edited as a stock
that is there, and the shank went 37 deep into a block of 75. It also read the simulated
stock by the middle of its cells, and missed a wall by up to half a cell. In a grid of
3,234 documents 390 programs were gained that way, and 78 of them had the probe in a
block. Now 270 are gained, and none has. We chose the rule that is easy to check.

`main` posts a touch under such a block when the user sets a clearance over it. That is
not changed here.

**A touch on a slanted face is not raised.** The ball meets the high side of such a face
before its tip is at the touch, up to 0.8 mm for a ball of 4 at 44 degrees. An earlier
version raised the probe there, and left the program to the path law of `main` (#9175).
That law does not read each of these jobs: a stock that the setup takes, with no clip,
is not walked. So the clearance stays, and `main` refuses the post.

**The way down is read again at each post** (`operation/probe_way_now.rs`). A path is made
for the blocks of that time. When the user then edits the block of an earlier setup with
no operation, no stamp moves and the path reads Ok. Our pre-review found the job: a block
of 5 became 50, and the kept path from Z85 posted with the holder 7 deep in it. `main`
refuses that job. So the gate that each post (the native one of Agie too), the preview and verify go through reads the
way of each raised probe again, by the rule of the generation and in the document of that
moment. It refuses the program by name when the way is not clear, or can not be read.

- **What is raised** comes from the path and the heights: it is one plain touch, and it starts above the clearance that the
  user asked for and above 25 over its touch. There is no mark in the path. So it holds
  for a file that was opened, and for a path of an earlier build.
- **A height that `main` makes for a plain touch is no raise.** Where no cut made the stock at the touch,
  `main` goes 25 over the whole block of the setup, and the touch can be lower than that
  block. Such a start is left alone.
- **No program of `main` was lost in the comparisons.** A stock that raises a probe is in
  the stamp of the probe, or in the one of an operation that cut it. A later edit of a
  block with no operation can end the reason of the raise and leave the path. Then the
  way is read, and it is refused only where a block is in it.
- We did not choose a stamp. It would make files Stale for each edit of a block, also
  where the way is still clear, and a file of `main` could read Stale.
- We did not choose a mark in the path: a path of an earlier build does not have it.

**The room** is read by the two laws of the machine check: the end of the Z travel, and
the Z stroke over the span of the setup at the gauge line, with the paths that exist when
the probe is made. A machine whose Z is inverted, or a setup whose Z is flipped, is not
read: the clearance is the one that the user set.

**The room at the first generation is not proved.** The probe is the first operation of
its setup, so the operations after it have no path when it is made first. A raised probe
and a deep operation after it can then be past the length of the Z slide together. Only
a probe that `main` refuses is raised, so no program is lost. The refusal of the slide
gets a second line with the reason (`raised_in_the_span`): the probe, the height of the
stock, the height that it went to, and "generate it again". A new path is made with the
paths of today, keeps the clearance of the user, and `main` then names the stock. Where
the other operations of the setup are past the slide with no probe, a new path of the
probe does not help: the first line of the refusal is the one to act on.

**No room for 25 over the stock.** Settled by the owner: the program is held. The path
keeps the clearance of the user, and the law of `main` refuses it at the post with the
height of the stock. The end of the stroke is not taken in place of the margin.

**Another machine after the path was made.** A raised clearance can be past the Z stroke
of the new machine. The machine check holds the program, and this change puts the reason
before the numbers of the stroke: the probe, the height of the stock, the height that it
went to, and the end of the stroke. A new path has no room for 25 on that machine, so
"generate it again" alone would not help. The advice is a clearance over that stock and
in the stroke. Where the stroke ends under the stock, the message says that this machine
has no stroke over it.

The touch point, and so the height that the work offset gets, does not change.

**A path can differ from the one that a new generation gives, and read Ok.** That is the
price of no stamp. The laws of `main` judge the path that exists, and the way down of a
raised probe is read again at the post (above).

**Earlier versions of this change, and why they went.**

- A raise for each mode of the probe: see "Which probe is one plain touch".
- 25 over the stock beside, always: it held a program with a clearance of 330 over a
  stock of 316 and a stroke that ends at 336.55.
- The highest stock in all the setup as the reason to hold: `main` now has that law
  itself, for the first rapid of each operation.
- A hold at the post for the way that six posts go: see above.
- The ridge of the uncut block within four cells of the grid: it raised a clearance that
  was over all the stock, where a Face took the ridge off.
- A reading of the stock of its own, with a band of 0.002 "on the stock": see above.
- A stamp that moved for a clearance near a block: files read Stale and got the same
  path back.

**Not in this change.**

- A probe in another mode than the plain touch. It has the clearance of `main`, and `main`
  refuses it under a stock beside its block. On Fanuc and Doosan DNM the `G43` of such a
  probe states the clearance of the operation, as on `main`, also where that is under the
  start of its path.

- The heights page of the operation shows the clearance that the user set, not the raised
  one. It shows a draft, which has no path yet. The setup sheet and the program are right.
- An operation in the setup of the probe that goes lower at the gauge line, and that is
  added, or generated again with a lower floor, after the path of the probe was made,
  can take the room away. The machine check then holds the program, with the reason
  above.
- A clearance that the user fixed is raised with no note when the path is generated. The
  path, the `CLR` column of the setup sheet and the program show the height. `main` does
  the same for the margin over the own block.
- Each other operation in a setup with a small block of its own. Its clearance is from
  that block. The laws of `main` (#9164, #9175) read these paths at the post.
- The body of the probe on its way down to the touch, against the stock beside it
  (#9175 on `main` reads the shank and the holder in the moves of the path).

**Cost to change later.** Small: the rule is `over_the_stock` in
`operation/setup_probe_aim.rs`, `operation/probe_plain.rs`, `room::clear_of`, `operation/probe_way_down.rs` and
`operation/probe_way_now.rs`.
