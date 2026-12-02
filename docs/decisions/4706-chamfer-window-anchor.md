## #4706 - Interpolate the chamfer window anchor

**What was decided.** Read the silhouette radius at each chamfer window
end. Use the largest radius at a sample station, within the existing
`EPS_S` station equality tolerance. Between samples, interpolate the
silhouette chord. The cone deviation check still uses the operation tolerance.

**Why.** A window ending at z = −14.05 on a 45-degree chamfer has a radius
of 9.95 mm there. The 0.1 mm sample lookup used the 10 mm radius at the
adjacent corner, causing a false 0.050 mm cone deviation.

**Considered and dropped.** A wider cone deviation tolerance could also
admit an incorrect face. Using the first sample at a corner could select
the inner radius on an end face.

**Cost to change later.** The radius lookup is private to the contour
module and serves only the two chamfer anchors. A future change would need
to preserve the inset and corner cases in the turning suite.
