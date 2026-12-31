## #10284 - 3D Pocket cuts each flat floor to its height with no stock to leave

**Decided.** With a stock to leave of 0, a flat floor below the first level
plane gets a level of its own at its height, as it has with a stock to
leave. The level cuts the band of that floor only (#5446). This holds for
each 3D Pocket ladder (plain, Trochoidal, offset shells, rest roughing,
picked and predrilled entries) and for Multi-Axis Rough, which uses the plain
one. The rotary wrap finds no flat floors, as before.

- The level is at the highest corner of the floor, thus never under a corner.
- Floors that lie at most 0.001 mm apart share one level, at the highest. A
  floor at most 0.001 mm under a ladder plane is left to that plane, and so is
  one at most 5e-7 mm over it (the material check reads the part 1e-6 mm over
  a plane). This takes in the rounding of STL numbers and of a turned setup.
- A ledge that is narrower than the tool radius, beside a wall, has no room
  inside the #5446 band. For these levels the band reaches one more radius out
  there, so the tool goes along the wall. A ledge narrower than a sixth of the
  tool diameter is left out and named: with a lap for each ledge, a relief in
  steps of 0.05 mm went from 2048 moves to 55436. Without them it takes 8856.
- The band has no air beside the stock.
- A floor's level is cut on trial. If the tool has no permitted entry there, or
  the level cannot keep a start or exit point, the level is taken back whole
  and a note names the floor and what stays on it. The operation is not
  refused for it.
- After such a level the tool goes back over the place it came from. Thus the
  next plane is entered as it was before this change.
- At most 100 floor heights get a level, the ones with the largest area. A note
  counts the others. The limit of 100000 levels does not count them, so no job
  gets refused for its flats.
- In a rest pass, the level of a floor is not read as a plane that the first
  pass cut whole.
- A ledge that is left out can keep stock where a rest pass cleared it before
  by chance, in the same lap as the floor beside it: 2 of 320 random parts, on
  2.0 and 0.2 mm2. The note names it.

**Why it was not so before.** #2088 looked at the first interval only, #3669
kept its bound, and #5795 dropped the deeper floors for their cost: a level was
then a lap of the whole region. #5446 took that cost away. No safety reason was
written, and a level exactly at the floor passes the material check.

**Stamp.** A Pocket 3D or Multi-Axis Rough with no stock to leave and more than
one step from Top to Bottom reads Stale once. The model is not read for the
stamp, so a part with no such floor reads Stale once too, and it generates the
same path again. A search of all facets at each status is too slow.

**Considered and dropped.**

- To refuse where a floor has no entry: 8 of 804 jobs of the random comparison
  would have changed from a path to a refusal.
- A whole lap at the floor's height: this is the cost that #5446 removed.
- The air beside the stock in the band, as #5446 has it: the first ring then
  lies in the air, and a tool that cannot plunge lost the entry to a floor of
  20 x 20 mm at the stock's edge.
- To move the ladder planes onto the floors: it changes each cut under them.

**Not in this change.** The band of a floor above the first plane, and of each
floor with a stock to leave, still misses a ledge narrower than the tool
radius beside a wall. A floor whose corners are more than 1e-6 mm apart is
still not read as flat.

**Cost to change later.** The rules are in `machining3d/deep_floors.rs`. A
change of a level or of a band there changes stored paths, and needs a stamp.
