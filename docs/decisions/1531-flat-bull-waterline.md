## #1531 - 3D Finish Waterline takes flat end mills and bull-noses

**Decided.** 3D Finish accepts a flat end mill or a bull-nose in its
Waterline pattern only, at a stated `stepdown` (a new optional field; absent
in every older file). The levels are planned with the cutter's own shape
(`finishing3d::shaped_waterline`, the `shaped` module): each level is the
outline of where the cutter's axis may not go, cut as whole closed loops
with straight moves. Every other pattern refuses those tools by name and
says to pick Waterline (`operation::finish3d_tool`), at creation, at a
pattern edit or re-tool, in the tool problem the tree and the post read,
and again at generation. A ball's behaviour does not change: its arm is
untouched, and a ball refuses a stated stepdown by name.

**Mesh.** The levels are planned on the mesh the operation reads, and the
verdict judges the path against that mesh, as ball Waterline does. A
default STEP import may stand up to 0.005 mm inside the true surface, so
a path clear of the mesh may stand up to that far into the CAD. On the
coarse meshes of our pilot this was 0.0035 to 0.0046 mm: that is this
limit, not a planner fault. Changing the shared mesh or fidelity code was
considered and dropped for this PR.

**Verify.** Law (f) judges a flat end mill as it already judged a straight,
upright bull-nose cut (#3808): the solid sweep of the real cutter against
the model for gouge, any arc or tilted cut held as a gouge, and the rest
reported unmeasured (`rest_unjudged`), which holds the post. The sphere
envelope scan would have judged a flat tool as a ball, which can miss a
gouge. Measuring the concave-fillet rest for these cutters is the next
step; until it lands, these paths generate and verify but do not post.

**Links.** Rapids stay at or above a rapid floor 1 mm (`TRAVEL_MARGIN`)
over the top of the model and stock; below it the tool feeds down and up
in the column of its entry. The retract plane is raised to that floor when
it is lower, with a note. A clearance inside the margin is refused by name.

**Not read yet, refused by name.** Fill openings, ramped entries, straight
gap links, a stated chord tolerance, area controls, picked faces, 'Do not
touch' items and picked start or exit points. A tool that is not
centre-cutting is refused when an entry plunges into the solid.

**Cost to change.** The planner is its own module; a later rest law, arc
fitting or ramped entries replace pieces of it without touching the ball
rings. Planning time grows with facets times levels; it is not bounded.
