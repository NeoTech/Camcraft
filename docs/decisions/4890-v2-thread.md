## #4890 - Thread on the V2 path planner

**Decided.**

- Under `DEBUGGING V2 PATHS`, a Thread plans with `machining2d::thread_v2`. The
  old planner stays the default, and its path does not change. No stage of the
  kernel changes: a thread needs a helix guide, not a base strategy (design
  record 1.2), and the helix of the entry stage only goes down and is set by a
  ramp angle, while a thread also rises and its lead is given.
- **The post is held on each route**: the app, the script, the CLI and the MCP.
  One test reads the four (condition of the maintainer session on the issue).
- **One groove.** Each pass, level and start joins the helix at one height.
  The arc in and the arc out follow the angle about the axis, so the tooth is
  in the groove while it engages. In a hole the half circle from the axis does
  that exactly. Beside a boss the arc is posted in 16 pieces or more, and the height
  of each end is on the groove. Between the ends the tooth is off the groove by a
  length that grows with the lead, so a steep thread with several starts gets
  more pieces: at most half of the 0.005 mm of the judge. A fixed 16 refused
  threads that the old planner cuts (4 starts of 6 mm on an 8 mm boss). The old planner gives that arc one even rise.
- **The feed is the feed of the tooth** on the arcs in and out too. The old
  planner uses the feed of the helix there, which is faster than the stated
  feed inside a hole.
- **The moves are the judge.** The planner reads its own path: the hand and the
  phase of the groove (0.005 mm along the axis), no crest past the depth, no
  tip below the floor, only feed arcs in the wall, no rapid below the top, and
  each turn cut to its full depth at 24 angles about the axis. A path that
  fails one of them is refused by name.
- **The contact angle is read and stated, not limited.** A Thread has no
  engagement limit: the infeed sets its load. The reader is exact geometry on
  the wall that the pass before left, as decided for the slot in #8837. It is
  not the reader of a flat stock: the turn of the helix before is one pitch
  away and clears nothing at the height of the tooth. The largest angle in the
  cut and on the arc in is a note of the path.
- The arm of the operation is shared: the parameters, the picks, and the judges
  of the R plane, the open hole and the wall run for the two planners.
- **The depth rules are shared.** The run past the exit of a through hole
  (#9142), the least depth and the note on a thread of less than one turn
  (#9122) are those of the old planner. Beside a boss the V2 arc climbs a little
  less than that rule reads, so there the note states a little less thread than
  the path cuts.

**Dropped.**

- A limit on the contact angle that the user did not set. A tool nearly as wide
  as its hole touches a large part of its rim at a small depth on the arc in, so
  a limit can refuse a sound thread.
- A lead that the old planner refuses beside a boss (a steep lead with several
  starts). The V2 arc could keep the groove, but the door of the operation
  refuses it first, for the two planners.
