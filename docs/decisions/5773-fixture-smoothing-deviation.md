## #5773 - The fixture check judges steel against the smoothing deviation of the path

**What was decided.** Where the setup of an operation turns smoothing on, the
fixture check grows each box of steel by the deviation that the operation asks
of the control (`smoothing::deviation_of`, the `tol_mm` of its smoothing ask)
before it sweeps the cutter and the holder (`fixture_struck::op_hits`). A clamp
that the nominal sweep clears, but that stands inside the permitted deviation,
is now a fixture hit. It blocks the post like each other fixture hit. With
smoothing off, the check does not change.

**Cause.** `op_hits` swept the nominal path only. The post writes the deviation
(for example `CYCL DEF 32.1 T0.10` for a 0.20 mm finish ask), and the control
may leave the path by that much. A clamp 0.05 mm from the nominal sweep was
reported clear (test `a_clamp_inside_the_smoothing_deviation_of_the_path_blocks_the_post`
read no hit before the change).

**Why growing the boxes.** A path that moves by at most T in each direction
touches a box if and only if the nominal path touches the box grown by T (a
cube grown by T holds each ball of radius T, so the check is the same or
stricter). One change in `op_hits` serves the post gate, the findings, the
viewport tint and the singleton replay, because they all call it.

**Why the same T for each post.** The app does not know which dialect smooths
a given operation, and some posts (Fanuc `G5.1`) write no tolerance word at
all: the control then uses its own setting. The ask of the operation is the
one number that the app holds. A control with a looser own setting is a limit
that this check cannot see.

**Meshes.** A mesh only refines a box hit against the nominal path. With a
deviation the boxes judge alone, so a clamp that is a closed mesh is judged as
its box inside the band. This is stricter, never looser.

**Limits.** The check of an external NC program (`nc_sim`) reads no smoothing
ask and does not grow the boxes. The hit message does not name the deviation.
The growth is the whole `tol_mm`, as the issue asks, not the half that the
stack of the contour tolerance adds up to.

**Considered and dropped.** To refuse the post for each smoothing job with steel
near the path: it needs a distance anyway. To grow the cutter instead of the
steel: the holder bands and the rotary replay then need the same change in
three places.
