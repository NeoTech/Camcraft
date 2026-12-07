## #4648 - The move comparison reads an arc move by a sagitta limit

**Decided.** The motion-level move comparison
(`crates/motion/tests/kernel_laws/move_compare.rs`) reads an arc move
as chords whose sagitta is at most `TOL / 10` (0.001 mm). Before, it
used one chord for each 10 degrees, at any radius.

**Why.** The place gap of the island pocket with Auto was 0.0456 mm,
over `TOL` (0.01 mm). The kernel cuts the ring round the island
(radius 12 mm) as two arcs. The old planner cuts it as one arc and fine
polygon chords. The two cuts are on the same circle. The gap was the
sagitta of a 10-degree chord at radius 12 mm: 12 x (1 - cos 5 degrees)
= 0.0457 mm. The original reader used that polyline to measure the
place gap. The review changed how the reader measures the gap, as
described below. No kernel code changes.

**Considered and dropped.**
- Raise `TOL` for rings with arcs. Dropped: it loosens the law for all
  rings and hides a true chord error of the same size.
- Make the kernel chord its arcs like the old planner. Dropped: the
  kernel output is nearer to the true circle than the old output.
- A smaller fixed angle step. Dropped: the error still grows with the
  radius. A sagitta limit holds at each radius.

**Amended (review of PR #5237).** Chord points and vertices alone can
read a gap under the true gap. The review probe has two rings of one
arc and two lines. Their true gap is 0.0101 mm, and the chord reader
read 0.009968 mm, within `TOL`. So the place gap of a matched pair is
now an upper bound of the true gap (`kernel_laws/place_gap.rs`):

- Each move is read as a line or an exact arc. The distance to it is
  exact.
- A bisection with the Lipschitz bound finds the largest distance
  between two samples. The reading is never under the true gap, and at
  most `EPS` = `TOL / 100` over it.
- The polyline with `ARC_SAG` still chooses the pair and gives the
  direction. Replacing `ARC_SAG` with the old 10-degree step leaves the
  island Auto test green. No test pins `ARC_SAG`.

Considered and dropped:
- Add a fixed margin to the chord reading. Dropped: the vertex error
  has no small bound on long moves, so the margin is not safe.
- `EPS` = `TOL / 10`. Dropped: a gap of 0.009 mm then reads over `TOL`.

With the bound, the island pocket with Auto reads 0.0018 mm.

**Cost to change later.** Two constants (`ARC_SAG`, `EPS`) in the test
reader. The place reading cannot pass a true gap over `TOL`.

**Open on #4648.** Round a part (disc, dog bone), the kernel rings stop
at the stock edge, and the old rings run on into the air as whole
rings. The known-fail test keeps its marker for these cases.
