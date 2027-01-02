## #8650 - A 3D Pocket held for a link across its own arc is planned once more

**Decided.** The first plan of a 3D Pocket stays the answer wherever the post
takes it. Only where every finding that holds it is a straight feed that
crosses a flat arc of its own level is the operation planned a second time
(`operation/generate/clear_link.rs`). The arcs are read off the finished moves,
so they are the arcs that would really be posted. For the second plan they are
installed for the thread (`machining3d/keep_off.rs`), and two places of the
ladder ask them:

- `along_pass` keeps no dive spot whose link back to the pass start crosses one;
- `reentry::open_side` keeps no open side whose feed in crosses one.

The second path is posted only if it is better. Else the first path stays, with
its hold. Better means all of these:

- the post takes it, and no feed of it reaches carried stock that the setup does not
  declare. `run_one` says that hold on the finished path, after this choice, so the
  choice asks it of both paths: a first path with that hold is not planned again;
- each finding of it is one of the first path, at any move, with the same limits
  and no number that is worse (an engagement of 70 degrees is no partner of one
  of 41). Where it is not certain which way is worse, the finding must be equal;
- each note of it is one of the first path. Only the places "(x, y)" are left out
  of the compare: the same dive at another spot is the same note. Another word,
  another number or one more note of a kind is a new note;
- it leaves the same stock within the verifier's 0.01 mm, in Z and in XY, under
  every cut that only one of the paths has. The columns stand 1/32 of the tool
  radius apart (0.09 mm for a 6 mm tool), on a grid that is turned by 0.33 rad so
  that no straight wall lies between two rows. **Blind spot:** a difference whose
  part past the 0.01 mm is less than about one cell in area can be missed (0.009
  mm2 for a 6 mm tool: for example a strip 0.02 mm wide and under 1 mm long).
  An entry arc in the XZ or YZ plane is read as its chords: turned as it stands it
  would be another arc, and hide what is cut beside it.

A cancel is asked between the two plans. The arcs belong to one plan on one
thread: every job starts with none, also a job that a thread of the pool takes
while it waits inside another one.

This is one place for every way to generate (GUI, batch, script, MCP): the
second reading of the inputs is made in `collect_generating`, beside those of
#9212 and #8351, and the choice is made in `dispatch`.

**Why.** On a level the passes are planned as points and walked on arcs that
bow past them (`ARC_FIT_TOL`). The proofs of the dive link and of the open side
read the points. On a 30 mm cube with a step, the 6.35 mm rest op after a
12.7 mm rough dived 4.5 mm along the first pass at Z14 and fed back across the
arc of that pass: `verify` read a Crossing and held the post. The spot is now
0.5 mm further along the pass.

**Dropped.**
- To ask each level's fitted arcs ahead of the walk, in the first plan (the
  first form of this change). Which passes are walked on arcs is decided in the
  walk: with an engagement limit the first pass of a level is walked on its
  points. The entry was moved for arcs that are never cut, and 4 of 60 jobs round
  a round boss that `main` posts were refused or held at the next entry. The
  result must decide, not a forecast of it.
- To foretell the walk (leave the first pass out under an engagement limit). It
  mends the known losses, but it is a second copy of the walk's rule, and a clear
  link can still lead to a worse entry on a later pass.
- To copy the job and collect nothing for an operation that posts. `GenJob` holds
  about 16 types that are not `Clone`, and a worker thread has no world to read
  again. The second reading simulates no stock. It took 0.2 to 0.5 ms on parts of
  a few hundred triangles, and 49 ms of a 2.6 s generation on 640,000.

**Not covered.**
- Two straight feeds that cross, and a crossing with a move that changes height
  (ramps of a rest leg against its coarse leg, #7122): held as before.
- A second plan that is refused or held for something else: the first path and
  its hold stay.
- A ball or bull nose leaves other cusps where it goes down at another spot, if
  no later pass covers it. The compare then sends the second path back, and the
  hold stays: 5 of 35 second plans in 3,199 random jobs, with 0.03 to 0.13 mm of
  difference on such a spot.
- Multi-Axis Rough and Rotary Offset run the same ladder. The verifier's crossing
  law does not read their modes, so they are never held for this and keep `main`'s
  path. In 114 random Multi-Axis Rough jobs no link of `main` crossed an arc; the
  first form moved the entry in 2 of them all the same.

**Cache stamp.** None. No path that posts is changed, so no cached `Ok` path is
stale. A saved held path stays held, which is the safe side, until the operation
is generated again; over MCP that needs its name, because a generate without a
name skips operations that are up to date.

**Cost to change later.** Low: one module in the app, one in the ladder, and one
condition in each of the two filters.
