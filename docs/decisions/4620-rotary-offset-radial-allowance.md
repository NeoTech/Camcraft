## #4620 - Rotary Offset keeps the radial stock allowance at the model skin

**What was decided.** In the wrap's developed ladder, both the first plane
and the last plane move out by `stock_to_leave`: `q.top_z = rho_ref + leave`
and `q.bottom_z = rho_min + leave`, with the rapids following the top. The
three ladder calls of `pocket3d_air_split` now pass `p.stock_to_leave` as
their `axial_leave`, as the plain 3-D Pocket legs already do (#3669).

**Why.** The developed height is a radius. A plane one stepdown under the
stock skin landed on the part's skin and left 0 mm radially, although the
operation asked for 0.3 mm. Moving the ladder out puts the first skin level
at the skin plus the leave. The ladder's `z - axial_leave` island read is the
staircase law. A level whose `z - leave` read meets metal at that radius keeps
exactly the leave. When the metal sits inside the leave band, that level
reads solid and the cut steps up one level: the standoff is then greater than
the leave. A deeper level never keeps LESS than the leave, whether it falls
on the lattice or between rings, and a turned floor obeys the same law. The
last plane must stay at `rho_min + leave`: a plane under the whole mesh reads
as air, and the seam curtain would be cut down to the axis.

**Considered and dropped.**

- Pass `p.stock_to_leave` as `axial_leave` only, with the old planes. Dropped:
  it removes the skin plane instead of keeping the allowance. On a plain
  cylinder the ladder then has no skin level at all.
- Shift only the top plane. Dropped: the bottom plane's island read drops
  below the mesh and cuts the seam curtain to the axis. The regenerated
  catalog case then fails its envelope and rapid checks.
- Add one extra plane at `rho_max + leave` to the ladder's plane list,
  keeping the old planes. Tried and dropped: on a D-flat bar the extra
  plane put cut tips inside the part, and the per-level leave read no
  longer matched the wall the zigzag rings prove. Shifting the ladder
  keeps the plane list one legal level sequence.
- Widen the XY erosion in the developed ladder. Dropped: that erosion is in
  the developed (circumferential, station) plane, not in the radial plane.
  It cannot move a radial tip position at all.

**Cost to change later.** Low. Two source files and one directory-suite test
carry the change. `crates/motion/tests/multiaxis/rotary_offset_allowance.rs`
measures the skin tip radius. The catalog case that first showed the defect
lives in draft PR #4429, not on `main`; its program was regenerated on that
branch and measured at radius 10.292 to 10.301 around the requested 10.3.
