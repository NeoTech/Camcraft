## #4848 - Wire EDM open run: the run-out is judged exactly against the stock

**Decided.** The run-out (and the threading line) of an open run is split
at each crossing with a stock loop edge, the same split as the
enters-stock check of #4763. Each piece is wholly inside or wholly outside
the stock, and it is judged at seven interior points (the midpoint is
one). Two thresholds apply:

- Only the piece that holds the run's end (it starts within `EDGE_TOL` of
  the wire's end point) may stand up to the kerf offset deep. This is the
  wire's own kerf at the end. It is the old law, unchanged ("would cut
  into the stock past the run's end"). A piece that starts later, also
  closer than the kerf offset, is stock that the wire meets again (the
  pre-review of PR #4858 found this case: a rib 0.1 mm past the end).
- Every other piece may not enter the stock (more than `EDGE_TOL`). A
  piece of this kind is stock that the wire meets again after it left the
  run's end, for example a rib or a wall of a stock-from-model. It is
  refused by name: "the wire's run-out ... crosses the stock".

The 256 samples of the old check stay as a second witness.

**Why.** The old check sampled the line, and it refused only a depth above
the kerf offset. A rib thinner than two kerf offsets (0.33 mm with a
0.25 mm wire) was never refused, at any sample spacing. A rib between two
samples was stepped over. In the two cases the wire cut stock that the run
does not cut, and the program posted.

**Dropped.**
- Keep the kerf-offset threshold for a rib after the end, and only make
  the sampling exact. Dropped: a thin rib is still cut through.
- An exact maximum of the depth along each piece (the maximum of the
  lower envelope of the edge distances). Dropped: costly, and the
  crossing split already isolates each rib; the midpoint of a chord of a
  strip is its deepest point.
- Find a shorter run-out that stops before the rib. Dropped: the coarse
  scan finds the first clear point; a clear window narrower than its step
  is rare, and a refusal by name is safe.

**Cost to change.** One function, `wire_edm::run_out::run_out_cut`.
