## #4996 - Wire run-out: a wall face on the wire centre line is judged

**Chosen:** the lead piece of a kerf band line is the stock that the run
leaves only when two tests agree. The first test is the old one: the
sideways step from the run's end to the band line crosses no stock edge.
The new test (`exit_chord` in `crates/motion/src/wire_edm/run_out.rs`)
reads the chord from the run's end to the point where the band line leaves
the stock. On the exit edge, the depth along that chord falls linearly
from the depth at the run's end to zero. The test permits a quarter of
the line offset more, plus `EDGE_TOL`. If one chord sample is deeper, or
the band line never leaves the stock, the lead piece is judged like each
other piece.

**Why:** a wall face on the wire centre line starts at the run's end. The
sideways step touches it only at its start, or runs along the plate edge,
so the old test saw no crossing and passed a run-out that burns 0.165 mm
of the wall. The chord through such a wall stands about half the offset
deep, so it is judged. On a straight slanted exit edge the chord lies on
the edge, so the existing slanted-edge cases still pass. The run's end can
stand up to the kerf offset inside the stock (Right and Left wires), so
the allowance starts at the depth of the run's end.

**Dropped:**
- An "exit edge contains the run's end" test. It refuses a faceted or
  curved exit edge where the band line meets a neighbour facet.
- A cap on the lead piece length. A steep but legal exit edge gives a long
  lead piece, so a fixed cap refuses legal programs.
- A fixed chord tolerance of `EDGE_TOL`. It refused the Right and Left
  wires on a slanted exit edge, where the run's end stands inside the
  stock (the existing pin `a_rib_beside_the_run_out_line_still_passes`).

**Cost to change:** the test is one private function in `run_out.rs`.
The quarter-offset allowance admits an exit edge of radius down to about
half the offset; a smaller radius gets a refusal, not a wrong path.
