## #2223 - Cutter radius compensation (G41/G42/G40) in camcraft-gcode

**What was decided.**
- `camcraft-gcode` expands a `G41` (left) or `G42` (right) part contour in
  G17 to cutter-centre `cl::Move`s. Each centre move keeps the NC line of
  its block. The section's `Toolpath::comps` gets one `CompSpan` for each
  span, with the programmed contour.
- The radius: the `D` word in effect reads `ParseOptions::cutter_radii.
  d_registers` (`D` is modal). With no `D` word, the radius bound to the
  active tool (`tool_radii`) is used. All values are in mm.
- Engage: the next block with XY motion after `G41`/`G42` (the same block
  or a later one). It must be a `G0`/`G1` line at least the radius long.
  The centre goes from the uncompensated start point to the point offset
  perpendicular to the start of the first contour block. Cancel is the
  mirror: from the point perpendicular to the end of the last contour block
  to the uncompensated end point of the `G40` line.
- Inside corner: the intersection of the two offset elements (line/line,
  line/arc, arc/arc). The intersection nearest to the programmed corner is
  used.
- Outside corner: an arc of the cutter radius about the programmed corner
  point (clockwise for `G41`, counter-clockwise for `G42`). It is laid down
  on the line of the block that ends at the corner.
- A Z-only block keeps the offset. The centre moves in Z at the current
  offset point. A trimmed ramp or helix keeps the Z of its own end points.
- Refused by 1-based line (`GcodeError::CutterComp`): an arc as engage or
  cancel; `G41`/`G42` in a canned cycle or a canned cycle with
  compensation on; `G41`/`G42` in G18/G19 and a G18/G19 arc with
  compensation on; a `D` register with no value, or no `D` word and no
  bound tool radius; a negative radius; an engage or cancel shorter than
  the radius; an inside arc not larger than the radius; an offset element
  that runs against its own direction (a segment too short for the radius:
  gouge); inside offsets that do not meet; a side change, a new `D`, a tool
  change, a section state change, `G28`/`G30`/`G53`, a dwell or a stop with
  compensation on; a program end with compensation on; a change of the
  frame of the held moves (a `G10 L2` of the active work offset, or an A
  index turn) while compensation holds them; compensation at an A index
  other than 0 (a `G41`/`G42` read at an A index, or an A index turn while
  it is armed or active), at any radius. Compensation makes arcs at its
  outside corners, and only lines are turned into the part frame of an A
  index (#5091), so a corner arc would keep its XY plane and centre. Turning
  arcs into the part frame (plane and centre) would read these programs too;
  it changes the A index code for every arc and needs its own tests, so it
  is left to a later issue.

**Radius 0 and tangent joins.**
- Callers choose the reading of `D`. In wear mode the NC path is the
  cutter centre and `D` is the wear (often 0). In control mode `D` is the
  full radius. The crate takes the radii it is given.
- At radius 0 the centre path is the programmed path, element for
  element, with no corner element. An engage or cancel of any length and
  an inside arc of any radius are accepted.
- An offset arc ends on the ray from its centre to its programmed end
  point, at the radius of that point. The arc tolerance lets the end lie
  off the circle of the start radius; at radius 0 the arc then ends at the
  programmed point.
- A join that turns by 1e-3 rad (about 0.06 degree) or less is smooth: no
  corner element and no intersection. NC words with three decimals turn a
  tangent join on a small arc by a few 1e-4 rad. Before this rule such a
  join was an inside or outside corner by the sign of the rounding, and
  near-tangent offsets could miss each other ("do not meet") or meet at a
  point far from the corner. The step that a smooth join leaves is not
  more than the radius times 1e-3.
- A join that turns by pi less 1e-3 rad or more is a cusp. The tangents
  cannot give the sense of the turn, so the curvatures give it: the path
  turns left when the next element bends to the right of the last element
  run back. A cusp into the thin space between an arc and a line is an
  inside corner; a cusp round the tip of the part rolls. Two straight
  lines keep the sign of the turn, so a cusp too thin for the cutter is
  still refused as a gouge.
- At an inside corner the intersection on both elements is used first,
  then the one nearest to the programmed corner. At a cusp the two
  intersections are almost the same distance from the corner, and only
  one of them trims both elements.

**Why.**
- The outside-corner arc keeps the cutter at the radius from the contour
  all the way round. It is the exact offset. CamCraft's own centre path for
  a control-compensated contour has the same corners: the dexel test of the
  Fanuc golden `contour_control_comp.nc` agrees with it cell for cell.
- The engage and cancel law is the one that `crates/cl/src/cl/comp.rs`
  states for CamCraft's posts: the offset is set up over the straight
  `G41`/`G42` block and removed over the straight `G40` block, and the
  centre runs the first and the last moves of the span exactly. For the
  perpendicular leads that CamCraft posts, the common start-up and cancel
  behaviour of controls gives the same points.
- Holding the span until the cancel is the simple way to see the next block
  at each corner. The cost is that a stop or a section change inside the
  span is refused, not split.

**Reused from `crates/cl/src/cl/comp.rs`.** `CompSide` for the side,
`CompSpan` for the record of each span, and `CompSpan::is_sane` (through
`PathBuilder::push_comp`) to check that the record chains onto the centre
moves. That file holds the data types and the engage/cancel law, but no
offset geometry, so the offset lines, offset circles, their intersections
and the gouge checks are new in `crates/gcode/src/comp_offset.rs`.

**Done-means, the stock check.** The issue asks to match the dexel stock
removal "against the uncompensated path". The test cuts a dexel block with
the expanded golden and with the centre moves that CamCraft generated for
the same op (the path with no compensation words), and asserts each column
height is equal. The computer-mode op is not used: its ring is seamed at a
different point (`tests/control_comp.rs` says so), so its leads cut
different stock.

**Dropped.**
- Extending the two offset lines to their intersection on an outside corner
  (and extra straight moves on a sharp one), which some controls do by
  default. It leaves the same part, but it moves farther out past the
  corner, and it would not reproduce CamCraft's own centre path.
- Changing side or `D` inside a span, `G41.1`/`G42.1` (dynamic
  compensation, still refused by name), wear-only registers, and a look
  ahead past one block for gouges. Each is a follow-up when a program needs
  it.
- Splitting a span at a dwell, stop or section change.

**Cost to change later.** The corner rule is one function
(`comp_offset::corner`). A new start-up type changes only the engage and
cancel lines of `comp_offset::expand`.

**Sources (public only).** RS-274/NGC (NISTIR 6556) G40/G41/G42 and the
`D` word; ISO 6983; plane offset geometry. The test contours are invented,
and their expected points are worked by hand.
