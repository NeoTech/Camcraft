## #10435 - Rotary Offset cuts to the two ends of the model

**Decided.** The ladder of Rotary Offset insets its area by the tool radius
plus the stock to leave. The area ended at the end stations of the model, so
the ball centre stopped that distance before each end and a ring of stock
stayed there. Each side of the area that is at an end of the model now gets a
pad of exactly that distance (`rotary_offset_ends::rect_ends`). The ball
centre reaches the end plane and cannot pass it.

- **A window side inside the model gets no pad.** A fixed Top Z or Bottom Z
  there limits the tool edge, as before (#4687).
- **The cut can go one tool radius past the end plane.** The ball does that
  in Rotary Parallel also. If the bar goes on past the model, the ball cuts
  into that part of the bar. The guide says how far away the jaws and the
  tailstock must be.
- **A level below the skin of an end does not pass that end.** The ball
  centre also stays the radius plus the leave away from the end face. At an
  end with a dome or a point, the levels now go nearer to the end plane.
- **Two Adaptive tests have a new window.** One side of each window was at
  the end of the bar, so its band got wider. The windows have the same length
  and are now inside the bar. On the wider band of one of them, the Adaptive
  planner goes over its limit of 8 passes for each level and cuts the level
  with Offset rings. A note names that.
- **No new filter for the "too narrow" notes.** A plain bar had these notes
  before this change, from the strips at the seam.
- **Saved programs go stale one time** (`stamp_10435`), for Rotary Offset
  only.

**Why.** The finish after this rough went into the ring at its plunge feed.
Issue #10435 lists this as its first way, and it agrees with Rotary Parallel.

**Dropped.** A note that names the ring, with no change of the path: the
stock stays and the finish still goes into it. A pad on each side of the
window: that breaks the limit of #4687. A pad longer than the radius plus the
leave: the centre then passes the end plane.

**Cost to change.** Low: one function, and a new stamp for the saved
programs.
