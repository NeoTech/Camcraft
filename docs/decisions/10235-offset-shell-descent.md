## #10235 - An offset shell goes down into stock at the ramp angle

**Decided.** A feed of a 3D Pocket with Offset shells goes down into standing stock no
steeper than the ramp angle of the entry (3 degrees where the entry sets none). Before, two
neighbours of one ring, or the two ends of a link between rings, could lie one stepdown
apart in Z and less than a tool radius apart in XY, and the tool went straight from one to
the other: 57 to 86 degrees, with no word.

**What the tool does now** (`machining3d::shell_walk`):
- A link between two rings, and the link from an entry to its ring, keeps to the angle and
  arrives high. The ring behind it takes the rest.
- A ring goes down at the angle along its own line, turns, and goes back and out again until
  each vertex has its tip.
- A hop over an earlier cut goes straight down only as far as the whole tool disc is proved
  clear. The ring ramps on from there.
- Where the air is proved, the feed goes down as before (`machining3d::shell_air`).

**Why along the ring.** It is the zig-zag that a Ramp entry with an angle already makes. The
line is the ring's own, so it asks for no room that the ring does not have, and each height
is at or over the tip of its vertex, so the shell's proof against a gouge holds for each leg.

**What stays, by name.** Two notes, each once per path:
- A line too short for the angle is cut higher, at most on the level plane. That is the cut
  of the plain ladder at that place.
- A hop that lands with no line to ramp on is plunged there. A tool that is not
  centre-cutting is refused, as before.

**Dropped.**
- The entry of the operation (helix) at each such place. It needs room beside the ring, and
  its bore crosses the legs that the shell left higher.
- A lift and a new entry at each place: more air, and the entry meets the same step.
- A note only. The program would still go down in solid at the cutting feed.
- The ramp angle of the level link: that setting is for the move from level to level.

**What it costs.** The path gets longer, because the ramps go back and forth. The numbers of
the random jobs are in the pull request.

**Not decided here.** A Ramp entry with no angle still goes down in one straight leg from the
plane above. That is #10184.

**Cost to change later.** Small: one module, and one salt in the stamp of the operation.
