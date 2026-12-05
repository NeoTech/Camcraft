## #5260 - Judge a coplanar mouth facet at the thread's major radius

On a verified round wall, allow a mouth facet in the entry plane when its
nearest point sits between the minor and major circles. The cutter still
answers to the major circle. A tessellator can put a facet in this annulus
without giving it a vertex on the minor rim.

Keep the minor-wall, floor and exit checks. A common allowance at every Z
would cover a shelf below the mouth or geometry above it. An interrupted blind bore adds a separate proof. Require a slot side that
crosses the bore in plan and shares an oriented manifold edge with the
minor wall. Require an upward floor at the foot of that side. Follow
coplanar shared edges within the declared thread's annulus. Admit those
facets only for arc cuts with the cutting edge within the programmed
major radius, including the fit allowance. Outside this proof, the
usual solid check still applies, including to the shank and rapids.

A general annular exemption would also cover disconnected faces and
regions inside the bore. The slot proof uses the finish mesh the same
way during generation and pre-post re-verification.
