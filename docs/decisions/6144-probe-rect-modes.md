## #6144 - Probe operation: rectangular boss and pocket modes (centre and size in X and Y)

**What was decided.**

- Two new modes, `RectBoss` (a boss or a web) and `RectPocket` (a pocket
  or a slot). They are appended at the end of `ProbeMode`, because the op
  digest hashes the mode ordinal and the older modes must keep their
  digest.
- One new parameter `size: [X, Y]` (mm, the nominal full size). A size
  of 0 skips its axis, so a web or a slot is probed in one axis. Both 0,
  a negative size, or a pocket with no room for the ball and its
  back-off on a probed axis are refused by name at generate time (as the
  bore radius is). The digest covers `size` only in the rectangular
  modes. The project file writes `size` only when it is not `[0, 0]`
  (a size kept after a switch to another mode stays in the file, so a
  switch back keeps it). An older file loads with `[0, 0]`.
- The touches follow the round modes. A rectangular boss is touched
  inward, with a rise to the safe plane between touches, as the Boss
  mode is. A rectangular pocket is entered once at its centre and touched
  outward, as the Bore mode is. The centre comes from the existing mean
  of opposite trips (`found_axes`). No new centre logic was written.
- The size goes through the post stream as an optional `SIZE hi lo span`
  on each `FOUND ... AXIS` word. `hi` and `lo` are the measurements with
  the higher and the lower nominal trip. `span` is their nominal
  distance. The size deviation is `(trip hi - trip lo) - span`. The ball
  diameter is in both the trip distance and `span`, so it cancels out. A
  positive deviation is a larger feature for a boss and for a pocket.
- A new post hook `onProbeSize` gets the sizes. The engine calls it
  before `onProbeResult`, so the size test can end the program before
  the offset is written. A script without the hook refuses the operation
  by name (a warning, so the post is blocked), and the engine then does
  not call `onProbeResult` for that record: a caller that keeps a warned
  program (the standalone `post` binary) still gets no offset from an
  unchecked centre. On an inverted axis (`probeAxisInversion`) the mirror
  swaps `hi` and `lo`, because the higher world trip is the lower one on
  the controller; the span stays. Only `tormach.cps`
  defines it. The other probing posts (Fanuc, Haas, Sinumerik, Mazak,
  Doosan DNM, LinuxCNC, Mach4) refuse a rectangle by name.
- On Tormach the size deviation goes to `#193` (X) and `#194` (Y), in
  the program unit. A deviation past the op tolerance ends the program
  with `(MSG, PROBE <axis> SIZE OUT OF TOLERANCE)` and `M2`, the same
  test as the centre. The values are shown as `(DEBUG, PROBE <axis> SIZE
  ERROR #19n IN|MM)` inside `#<_task> EQ 1`, so the preview interpreter
  does not show unprobed values (as #4521 guards the offset write).

**Why.** The issue asks for the centre error and the size error in X and
Y, and allows one axis only. The posts already average opposite trips
for the centre, so a 4-touch rectangle needed no new centre code. The
size needs the pair of trips, which only the stream can carry. A
separate hook makes the refusal of every other post automatic and by
name. A post that wrote only the centre would hide the size that the
operator asked for. The size uses the same tolerance as the centre
because the op has one tolerance, and an out-of-size feature is the
same signal as an off-centre one: the probe found something other than
the model.

**Considered and dropped.**

- Reuse `radius` and `inset` for the two sizes: this gives no new
  field, but it gives two meanings to one word, and the UI and MCP would
  show the wrong names.
- Report sizes for the round Bore and Boss modes too: that is #6143. It
  would make every other post refuse the round modes. It is left to that
  issue, which can set `ProbeResult::sizes` for the round modes.
- A separate size tolerance: the issue asks for none, and it adds a
  field that the operator must set. It can be added later without a
  change to the stream.
- Refuse a rectangle with no size at command creation (`is_sane`): this
  would block the UI mode switch, which edits the mode before the size
  fields show. The refusal at generate time names the missing size.
- An `Edge`-only approach-distance law: there is none in the code. The
  stylus laws (`stylus_hits`, `stylus_reach_hits`, `search_advisory`)
  judge each move of each mode, so the rectangle touches get the same
  limits as the Edge touches without a mode branch.

**Cost to change later.** A size for the round modes is one flag in
`posting.rs` and the round pinning tests. Another post writes sizes when
it defines `onProbeSize`. A separate size tolerance is one more word on
the `SIZE` record and one op field.
