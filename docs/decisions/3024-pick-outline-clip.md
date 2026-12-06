## #3024 - Bound the stroke of an edge-on picked face

**Decided:** When a projected closed outline has an acute corner, start the
stroke at its sharpest corner. Repeat that point at the end and use the
open-path tessellator. This retains every outline edge and uses the
existing bounded joins for both the highlight ink and its halo. The
near-plane clipping and highlight cache keep their existing behavior.

**Why:** A legal, nearly edge-on face can project to a very thin triangle.
The closed-path seam produces a long miter at that corner. The regression
fixture on main `23d6185c37f1572ed260310710470c35cb88826d` produced a mesh
vertex 66,401.625 points from the outline. The required maximum is four
points, which includes the halo and anti-aliasing. The pin covers a thin
triangle and a thin rhombus, with every cyclic starting point.

**Considered and dropped:** Dropping the face or clipping its outline to a
bounding rectangle would hide valid edges. Drawing each edge separately
would change joins on the whole outline. The selected change uses the
existing tessellator and leaves ordinary corners closed.

**Cost to change later:** The choice is local to the cached highlight mesh
builder. A later stroke implementation must retain the bounded-vertex pin,
every visible edge, near-plane separation, and the still-frame cache pins.

The images below are actual egui renders of the same original diagnostic
fixture. The input is a thin triangle at `z = 2`, with world corners
`(-0.5, 0)`, `(0.5, 0)`, and `(-0.5, 0.0001)`. Its projected horizontal
extent is 300 to 500 points in an 800 by 600 frame. These captures show the
highlight overlay only. They do not show the complete application.

Before: the stroke reaches both frame edges.

![Highlight before the fix](3024-before.png)

After: the stroke stays with the projected outline.

![Highlight after the fix](3024-after.png)
