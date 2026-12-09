## #5645 - A leaning shank or holder is judged as its cylinder

**What was decided**

- Law (c) judges a leaning shank or holder band as the capped cylinder
  it is. The upright column that encloses the band stays a reject:
  a boundary sample outside the column cannot meet the cylinder. A
  sample inside the column is a hit only when the vertical line
  through it meets that cylinder below the rest surface. The band's
  lowest rim is also judged where it stands. Boundary samples are the
  face edges, and that rim can sit inside a part face, below the top,
  while every edge stays clear (#1303). A rim in the stock interior
  is not added: the stock walls stay the boundary reading.
- An upright band is unchanged. It is already that cylinder.
- An axis with no direction (zero or non-finite) cannot be read as a
  cylinder. The column stands, and the finding is
  `Warning::ShankEnclosure` with how far the column may stand past
  the cylinder. The axis door still names the move `NonFinite`.
- Law (c3), the mid-turn sweep, still reads the column. A feed whose
  pose does not change is not a sweep. A pose change that clears by
  millimetres can still be an enclosure reading of the swing.
- A tilted operation's planar laws walk the local path, where the tool
  is upright and the stock cap is the high corner of the box. That
  corner stands above the slab on the low side. The corner cap still
  convicts. When the caller passes the stock solid, a stock hit is
  dropped only when the whole band disc stands above the solid
  (#4816). A miss of that reading keeps the hit. No solid: the corner
  cap stands, and can only over-report.

**Why**

- The column is wider than the cylinder beside a long lean, by up to
  half the band's length times the sine of the tilt. On the measured
  run that convicted most leaning moves, the cylinder itself cleared
  the part by more than half a millimetre. The path must pass.
- A wall the cylinder does reach, including a shank a little wider
  than the ball, must still convict. The cylinder test fails closed
  on a graze.

**What was considered and dropped**

- Re-reading every leaning part hit against the part solid, as the
  posed rapid law does. The false hits are samples the column reaches
  and the cylinder misses, so the cylinder test on those samples is
  the reading. A solid pass would not see a height-field wall that
  has no mesh.
- Reporting every leaning column hit as an enclosure. A meeting the
  cylinder confirms is a collision, and the existing pins say so.

**What it would cost to change later**

- `ShankEnclosure` is a stored warning kind. Removing it is a project
  file change. Law (c3) can take the same cylinder test in its own
  change; this one does not move the sweep.
