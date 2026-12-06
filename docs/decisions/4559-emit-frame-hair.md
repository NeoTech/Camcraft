## #4559 - The converter refuses a point that a hair-turned plane would copy off its place

**Decided.** The converter of a kernel plan (`crates/motion/src/kernel_emit/pen.rs`)
keeps the whole plane frame (origin, normal, X and Y directions) for each
level. Each point that it writes (the points of entries, cuts, stay-down
links and lead-outs, and the centre of an exact circle) is still copied as
setup XY, but it is first compared with its true place in the frame. A point
whose copy is off its true place by more than the kernel tolerance
(`KERNEL_TOL`, 1e-6 mm) is refused with the existing reason `NOT_SETUP_XY`.
The plane check of 1e-5 per component stays as the first test.

**Why.** The plane check accepted a turn, a tilt or a shift below 1e-5 and
then dropped it: 9e-6 rad at local X 1000 put the tool 0.009 mm off in Y
(or in Z for a tilt). The issue asks for "refused, or transformed to within
1e-6". A refusal by name is the Prime Directive's visible answer, and it
keeps each level flat in Z, which the later move checks expect. A point near
the origin of such a plane, where the copy is within 1e-6 of the true
place, is emitted as before.

**Dropped.** A full transform of each point to its true place: it would emit
a slightly tilted level (Z changes along the cut) for a plane that the
converter's doc and refusal text say it does not support yet (tilted
planes). A tighter plane check alone (for example 1e-9 per component): the
error grows with the reach, so a fixed check on the axes cannot bound the
error at an unknown X; the per-point check bounds it where the point is.

**Cost to change.** A later phase that supports tilted planes replaces
`Frame::place` with the true transform; the pin
`a_plane_turned_by_a_hair_is_refused_where_the_copy_is_off` then changes
from a refusal to a check of the transformed place.
