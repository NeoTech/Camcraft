## #4739 - 3D Pocket judges a level by the true tip and names each skipped level

### 1. A skipped level gets a note, not a held warning

The 3-D ladder skips a level when its open area cannot hold the tool and
the stock to leave. Before this change that skip was silent: the op read
as a clean ok while material that it had to remove stayed. Now the
ladder adds one note to the path that names each skipped level by its Z
and gives the reason:

    3D Pocket skipped levels that are too narrow for the 6 mm tool and
    0.2 mm stock to leave. Material stays at these levels: Z16.5, Z15

The note does not hold the post. Why, by the Prime Directive:

- No move is unsafe. The skip removes cuts, it adds none. Each move that
  stays is proved by the same laws as before, and the verify still judges
  the path.
- Material that a tool cannot enter is the normal result of a rough.
  Corners, fillets and slots narrower than the tool stay for a smaller
  tool. A held post for each such level would refuse legal programs.
- The silent wrong result was the silence. The note removes it: the path
  states what it did not cut, and where. The op page shows the note as a
  warning line of its status banner (`OK · N moves · 1 warning`), as it
  shows the "waterlines off" note of a finish. The banner line does not
  hold the post either.
- The same rule is already used: the "Do not touch" ladder notes the
  levels that it blocked, and an all-air finish has a note, not a
  warning.

When no level cuts at all, the op still refuses with the words that it
always had ("nothing to cut: the open area is too narrow ... at every
level").

A rest leg (the half-stepdown pass of "rest roughing") adds no note. Its
targets are the remnants that the coarse pass left, which are often
narrower than the tool by nature, and the simulation's report is its
verdict. The coarse pass of the same op still names its skipped levels.

A level that the model fills (no open area at that plane) is not a
narrow level and gets no note. Example: a level inside the axial stock
to leave of a floor.

Dropped: one note per level (many lines on a deep part; the one note
names each level). A new advisory `Warning` kind (a file format change
for the cached warnings, for the same statement).

### 2. The fit of a ball or bull nose is read by its true tip

The flat law erodes the open area at the tip plane by `r + s`. That is
exact for a square end, whose full radius stands at the tip. A ball or a
bull nose is narrower there, so the flat law skipped levels that the tool
fits.

The law. Let `c` be the corner radius (`r` for a ball), `s` the radial
stock to leave and `a` the axial one. The tool offset by `s` has, at the
height `t` over the tip, the guard radius

    g(t) = (r - c) + sqrt((c + s)^2 - (c - t)^2)   for -s <= t <= c
    g(t) = r + s                                    for t >= c

The islands only grow as the plane falls. So on a band of tip heights
`[t_k, t_k+1]` all material is inside the islands at `z + t_k`, and the
guard is at most `g(t_k+1)`. The centre area is the intersection of the
open areas at `z + t_k`, each eroded by `g(t_k+1)`, for bands from
`t_0 = -a` to `t_n = c`. The bands are equal steps of the guard radius,
at most 0.05 mm (`FIT_STEP`, at most 64 bands). The area is a bound: it
can only refuse room, never give room that the tool does not have. It
comes within one step of the true area.

The area at a plane is legal at each plane above it, so the superset law
of the entry arms stays true.

This law runs only on a level that the flat law finds empty. Each level
that cut before keeps its moves exactly, and the cost (one slice for each
band) comes only where a level would be skipped. The top band (full
radius) is read first, so a level that is too narrow for the tool's
widest part stops after one slice.

The rule by hand, for a ball in a round-floor slot. The slot has half
width `w` = 3.1, a floor of radius `w` about the axis at Z17.1 (lowest
point Z14) and walls up to Z20. A ball of radius 3 with its tip at `z`
has its centre at `z + 3`.

- Above the axis the walls hold the ball while `|x| + 3 <= 3.1`, so the
  centre stays within `|x| <= 0.1`.
- In the floor, a sphere of radius 3 is inside a cylinder of radius 3.1
  while its centre is within `3.1 - 3 = 0.1` of the axis.
- So, with 0 stock to leave, the tip reaches Z14.1 with the centre on
  the axis, and Z14.0 (the floor's lowest point) at the limit, with the
  centre 0.1 under the axis. The issue gives Z14.1 as the limit; Z14.1 is
  reached, and the true limit is Z14.0.
- The banded bound reaches Z14.1 here because the gap between the two
  circles at each height is at least 0.10 mm and the band step is
  0.05 mm. It does not reach the exact tangent at Z14.0: at the tangent
  point there is no room for a step.
- With 0.2 mm stock to leave, the guard is a sphere of radius 3.2 and its
  equator (6.4 mm) does not fit the 6.2 mm slot. It fits only while the
  equator is over the block top Z20: at a tip `z >= 17` its half width at
  Z20 is `sqrt(3.2^2 - (z - 17)^2) <= 3.1`, so `z >= 17.79`.
- A bull nose of 8 mm with corner radius 1, in a slot of half width
  4.1 (floor axis Z18.1), stepdown 1.3 from Z21. The guard is the flat
  3 mm plus the corner circle about the point 1 over the tip. At Z17.1
  the corner centres are on the axis plane and fit while
  `|x| + 3 + 1 <= 4.1`, so Z17.1 cuts with the centre within 0.1 of the
  axis (the flat law refuses it: the tip plane is 7.95 mm wide). At
  Z15.8 and lower the corner centres are 1.3 or more under the axis and
  need `|x| + 3 <= sqrt(3.1^2 - 1.3^2) = 2.81`, so no centre fits. A
  guard without the flat term `r - c` reads the tip as a ball of radius
  1, and cuts these levels into the floor. The test
  `a_bull_nose_fits_by_its_flat_and_its_corner_together` pins this.

Dropped: the rule "the section at the widest height holds the full
radius and the tip-plane section holds the tip's own radius". It is
not safe. A ledge that comes into the slot between the two heights
touches the ball, and neither of the two sections sees it (for example
a ledge 1 mm over the tip that leaves the slot 2 mm wide: the ball is
4.5 mm wide there). Also dropped: the tip law on every level (it would
change each ball 3D Pocket near sloped walls and cost up to 64 slices on
each level; it can come later as its own change).

### 3. The tool's corner rides `Approach` as a runtime field

`Approach::tool_corner` carries the corner radius to the ladder. It is
not saved and not in the op's digest. The generation lays it over from
the tool, as it does for `center_cutting`. The value is the corner of
the cutter that the verify trusts (`Cutter::judged`), so the generator
never gives itself a tip that the verify would not accept.
`Pocket3DParams::validate` refuses a corner that is not finite, is
negative or is more than the tool radius.

Only the 3D Pocket sets it. Rotary Offset and Multi-Axis Rough also use
the ladder; they keep the flat law (safe, and out of this issue).

Dropped: a new field in `Pocket3DParams` (88 struct literals in the
tests to change for one number), or a new argument on each entry point.
To move it later: add the field, fill it where the app builds the
params, and read it in `tool_fit::center`.
