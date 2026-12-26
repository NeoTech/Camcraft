## #8072 - 3D Finish stock to leave: plan the grown ball, judge the grown part

**Decided.** 3D Finish takes `stock_to_leave` (mm, 0 by default). With a
ball-nose the pass keeps that much on the model along the surface normal.
This PR has the field, the path, the verdict and MCP. The row on the 3D
Finish page is a later PR. The note on narrow ground is the last section.

**Why.** A semi-finish leaves an even skin for the finish behind it, and a
finish can leave stock to sand or polish away. Until now 3D Finish could
only cut to the model.

- **One planning frame.** A ball of radius `r + s` concentric with the real
  ball is the set of points within `s` of it. So
  `motion::finishing3d::Leave` plans the whole run for the grown ball, with
  each height `s` lower, and lifts the finished path by `s`. Every pattern,
  the area clip, the links and hops, the ramps, the boundary pass and the
  picked start and exit read that one frame. A concave corner tighter than
  `r + s` keeps more than `s`, never less.
- **The real ball's cusp.** The planning tolerance is `tol * r / (r + s)`,
  so the spacing laws, which read `r * tol`, give the real ball's spacing.
  The scallop ceiling is asked of the real ball before it grows. This is
  the reading of #7409 for the rotary kinds.
- **The verdict.** Law (f) judges the part grown by the allowance, with
  #7409's scan (`stock_sim::scan_leave`) and its field
  (`VerifyContext::ball_leave`). `verify::finish_ball_leave` says when. The
  rest and the scallop stay the real ball's. A pattern copy is judged the
  same way at its own place.
- **What no upright ball can reach is named, not held (#7588).** The rule of
  the bare finish holds with an allowance. Its proof covers each point of
  the column between a hidden top and its roof, so the stock over the
  allowance there is out of reach too. It reads the real ball, not the grown
  one.
- **A cut into the allowance holds the post.** Past the tolerance it is an
  envelope gouge, as on the rotary kinds. See the open question below.
- **Ball-nose only.** A flat end mill or bull-nose grown by `s` is another
  bull-nose, and their Waterline planner is not shown to cut that. Every
  other cutter refuses a value that is not 0 by name: where the operation is
  made, edited or re-tooled, in the tool problem that the post reads, and at
  generation.
- **0 is bit for bit.** `Leave` is the identity at 0, the project file does
  not write the key, and the stamp gets no bytes. A negative or non-finite
  value is refused by name.
- **Conservative at the links.** The links read the real prior stock against
  the planned path, which is `s` lower than the posted one. So a link may
  hop where it could have fed. It never does the reverse, and verify judges
  the posted path.

**Open for the maintainers.** Is a cut into the allowance a hold or an
advisory? This PR takes the stricter reading. A test cuts 0.2 mm into a
0.3 mm allowance and still clears the model by 0.1 mm: that is held. An
advisory would let it post, and the next operation would plan on stock that
is not there.

**Dropped.**
- Raising the tip by `s`: on ground of slope `a` that leaves `s cos a`, and
  nothing on a wall. A test pins that this fails.
- Moving the mesh along its vertex normals: not exact at creases.
- A verify field of its own: `ball_leave` already has the meaning.
- Letting the program check accept what a finish cuts inside its own
  tolerance. That loosens a safety verdict and is not proposed here.

**Cost to change later.** Low. `finishing3d/leave.rs` holds the planning law
and `finish_ball_leave` the verdict's. An advisory would be one branch in
law (f).

## #8072 - the note on narrow ground

**Decided.** A 3D Finish that leaves stock names one place where the tool
goes in and the tool with that stock around it does not: of the places that
it read, the one where the pass stays farthest off the model. It is a note
of the operation: it changes no move, no verdict and no posted line.

> 3D Finish: narrow ground keeps more than the 0.300 mm stock to leave - the
> tool fits at X-8.62 Y-0.12 Z8.00 (mm, model coordinates; one of the places
> that keep as much), but not with that stock around it: this pass stays
> 6.983 mm off the model there

**Why a note.** On such ground the pass keeps more than the allowance. That
is not a gouge, and `verify` says nothing: the ball never came near it. The
next finish pass meets the full amount, so the user must know it. A hold
would refuse a correct semi-finish.

- **Where the tool itself fits.** A place is named when the tool touches the
  model there, the pattern cuts ground of that slope, the ball grown by the
  allowance cannot come as near, and the finished path does leave more. All
  four are read. Ground that is too narrow for the tool itself, or that the
  area, the top or the bottom keeps the tool from, is not named.
- **The pass need not stand over the place.** A slot that the grown ball
  cannot enter is the very case, and the pass stays out of it. The first
  version asked for a ball of the pass over the place and so named a lesser
  place on the slot's wall, or nothing.
- **The gate is a square corner.** In a corner of three square faces the
  allowance `s` moves the touch points so that up to `s^2 / (r + s)` more
  stays, at any part. That much and the tolerance are not named, or each box
  would get the note.
- **Walls with draft.** The ball is set down from each column and then slides
  down the model to where it rests. Between leaning walls that is the wedge
  point, wherever the lattice falls. A push out of one wall at a time needs
  thousands of steps between walls that lean 1 or 2 degrees, so a push solves
  the last three facets together.
- **The grown ball is searched from several sides.** One search finds the
  rest nearest to its start, not to the place. The grown ball starts toward
  the real ball's centre, straight up and along each facet of the place, and
  is aimed at the place again from each rest. Then the nearest rest walks
  toward the place in short steps, each one pushed out again: in a slot that
  gets wider, the grown ball comes nearest from the wide side. A plain search
  of our own is the pin, on a rippled relief and on such a slot: no place is
  named where it comes nearer than the gate.
- **The amount is this pass's.** It is the distance from the place to the
  nearest ball of this pass, read exactly. It stays only where no earlier
  operation took more: a smaller tool before this pass can have cleaned the
  place. So the text says how far this pass stays off the model.
- **Places that keep the same.** In a straight slot each point of the floor
  keeps the same. The first one read is named, and the note says "one of the
  places that keep as much".
- **Units and coordinates.** Each length is in the document's unit, and the
  unit is named. The place is in model coordinates, those of the path before
  the work offset is taken off at the post. An operation planned in a turned
  frame (a tilted plane, a work offset rotated about Z) gives the place in
  that frame, and the note says "the turned frame of this operation".
- **Four patterns are silent.** Flat, Pencil, Corner and Project cut chosen
  ground only. Waterline and Morph answer for steep ground only. Geodesic
  answers for all ground: its rings go down walls and it does not read the
  wall-ring switch.
- **Read on a lattice, from above.** Columns stand a quarter of the ball
  radius apart, and wider on a part of more than 250,000 columns, under the
  extent of the pass plus the ball radius. The note gives a place that was
  read. It does not say that no other place exists or that no place keeps
  more, and a pocket under an overhang is not read.
- **Saved projects.** The note is made when the operation is generated. A
  project saved before this change shows it only after the operation is
  generated again.
- **Cancel.** The reading asks for a cancel before each column.

**Cost.** The reading runs only with a stock to leave. It builds the
facet grid of the grown ball once and reads each column of the lattice
against the pass first, so most columns cost one look at the grid of the
pass. Only a column that the pass stays off sets the ball down, and only a
place that can change the answer asks for the grown ball. The times on
large meshes are in the pull request.

**Dropped.**
- Naming what the allowance adds to a corner that the tool does not clean
  either. The first version did that. On a rippled relief it named a place
  where a pass with no allowance leaves the same stock.
- The claim that a pass with no allowance would clean the place. The raster
  itself can step over narrow ground that the ball fits (#8061). The note
  says only that the tool fits, and how far this pass stays off.
- A new `verify` warning: it is a statement on the plan, not on safety, and
  each reader of warnings would have to know it.
- Naming each point where the grown ball does not touch the model: each
  inside corner has such points.
- The claim "the worst place". The lattice and the search from above can
  miss a place that keeps more.

**Cost to change later.** Low. `finishing3d/leave_tight.rs` holds the
reading, `leave_tight_pass.rs` the pass and the lattice, and
`operation/finish3d_tool.rs` the text, with one call in the 3D Finish
generator.
