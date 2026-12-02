## #4486 - The post section of a part-in-spindle setup on a mill

**Decided.** A part-in-spindle setup posts through a mill post that
declares `partInSpindle = true`. `tormach.cps` is the first one.

- **The stream.** Each operation of the setup states three PARAMs before
  its section: `PartInSpindle` (the stock's `H` register),
  `TableStationSide` (`-X` or `+X`) and `TableStationSpindle` (`M3` or
  `M4`). `WorkOffset` is the station's work offset, not the setup's.
- **The engine pass** (`post::table_station`). The turning path lies in a
  meridian half-plane whose radius runs along world X or world Y. A lathe
  post reads that radius. A mill control reads X and Y as they come. So
  the pass lays each section onto the XZ meridian: `X = origin + r`, Y on
  the axis, and a YZ arc becomes the XZ arc of the same shape. Then it
  mirrors a `+X` section in X about its origin with the mirror of #374.
  So a `-X` station reads `X = +r` and a `+X` station reads `X = -r`, in
  radius. The app's records stay in world coordinates, so the viewer's
  line positions do not move.
- **The script.** The preamble writes the station's work offset, then
  `G43 H<register>`, then `G53 G0 Z<safe>`, then `S.. M3` or `M4`. It
  writes no `T`, no `M6` and no `G49`. The first traverse states the
  clearance Z before it crosses X and Y. The
  speed is fixed and the feed is per minute (`G94`).
- **Refused by name.** An operation whose tool has no table station (the
  program gate, and the stream door). A post script without the flag. A
  station whose work offset another setup of the program posts at. A
  constant surface speed ask. A threading cycle. A flipped or rotated work
  offset. A point off the meridian, an arc about the axis, probing and a
  canned cycle off the axis.
- **The old refusal is removed.** The program gate no longer refuses each
  part-in-spindle setup that has work.

**Why.** The issue asks for the words through a milling post. A flag on
the mill post keeps one post for one machine: a file can hold a milling
setup and a part-in-spindle setup of the same mill. The mirror in the
engine uses code that goldens and the trace suite already verify.

**Dropped.**
- A dedicated script `tormach-mill-turn-spindle.cps` (#3407): it needs
  post routing for each setup, and a mill would need two posts. #3407
  stays open for what this PR does not do (see below).
- A mirror of the toolpath in the app: the viewer maps program lines to
  the records' world positions, and a mirrored path would highlight the
  wrong side.
- Reuse of `PARAM WcsFlip` for a `+X` station: that pass refuses turning
  sections, and a flip states a property of the work offset, not of a tool.
- Constant surface speed (`G96`), feed per revolution (`G95`) and
  threading (`G33`): they need a spindle encoder check (#3409).
- A fixed-speed fallback for a tool that asks `G96`: the gate judged the
  operation under `G96`, so a silent fixed speed is a different cut.
- Collision checks for the collet and the other table tools (#3408).
- The other mill posts: each needs its own golden. They refuse the
  section by name until then.

**Review round 1 (pre-review on 45ff87ec4).**
- Two part-in-spindle setups can post at the same work offset only with
  the same station (tool, side and spindle word). A different station at
  that offset is refused by name. Dropped: a refusal of each shared
  offset. The same station is the same tool tip, so it is one zero.
- A section lies in one meridian plane. Its first point off the spindle
  axis selects the plane (radius along X or along Y), and a later point
  or arc centre in the other plane is refused by name. A point on the
  axis is in each plane. Dropped: a split of the section at each change
  of plane. A move between the two planes goes around the axis, and that
  is not turning work.

**Review round 2 (review on 1e85984c4).**
- **Decided.** Before each part-in-spindle section, write a stock-load
  message that names the stock and its `H` register, then a mandatory
  `M0`. This includes the program start, a section after milling with
  Continue, and a change between two stock holdings.
- **Why.** The preceding section can leave a cutter or different stock
  in the spindle. The operator must load the specified stock before the
  post applies its length offset or starts a move.
- **Dropped.** A program-gate refusal without a stop. An explicit stop
  keeps valid operations available to post and requires operator action.
  Also dropped: omit the stop when the preceding holding is the same.
  A stop before each section needs no holding-identity comparison.
- **Cost to change.** To omit repeated stops later, track the holding
  across sections and pin each transition, including the program start.

**Review round 3 (review on 54fea575d).**
- **Decided.** Apply the existing clearance-before-XY rule to each
  part-in-spindle section. Write the stated clearance Z before the first
  X/Y move. Use the retract plane when no clearance plane is stated.
- **Why.** Machine-top Z does not prove clearance for a long spindle
  holding. If the stated clearance is outside Z travel, the control must
  stop on that Z block before the stock crosses a stationary table tool.
- **Dropped.** Keep XY first after the machine retract. The post has no
  physical station height or stock length-offset table that could prove
  clearance for that traverse.
- **Cost to change.** A different traverse order needs a physical
  clearance proof for the holding and the table tool before posting.

**Not decided here.** The setup's own work offset is not written for a
part-in-spindle setup, but the one-file slot law (#196) still reads it.
The arc sense on a `-X` and a `+X` station needs a PathPilot check on the
machine before a real cut (#2580, research item 5).

**Cost to change.** Three PARAM names, one manifest flag, one engine
pass and one branch in `tormach.cps`. A new post adds the flag, the
branch and a golden.
