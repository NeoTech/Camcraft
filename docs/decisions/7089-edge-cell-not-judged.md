## #7089 - an edge or overhang cell is not judged, not "below the model"

**Decided.** The program check's column verdict (`stock_sim::wall_slack`)
leaves a candidate NaN when the column sits more than the tolerance below
every facet covering that point, and open air lies within 1 mm. That is
a lip the tool can pass under. The post says those cells were not judged.
It does not call them a gouge. A cut that stays above the lowest skin, a
through-cut farther than 1 mm from the silhouette, and a through-cut in
the interior, still convict at the centre's own depth. The reach stays
1 mm on a coarse cell: four cells of the program lattice is about half a
tool radius, which would leave a real cut along the edge unjudged. The
wall slack (#299) is unchanged.

**Why.** One height per cell cannot tell a finish that runs off an edge,
in the air under the lip, from a cut through the part. Charging the air
as "below the model" blocks a correct program. A hole through the
middle, or a boss cut down onto the face it stands on, is still a gouge
the column can see. The exact sweep is the check that can see the air
under a lip; the column says it did not judge those cells.
