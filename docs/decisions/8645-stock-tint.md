## #8645 - A stock face in the plane of a part face is one even tint

**Decided.** The see-through stock and the fill of the machining region are drawn with
a small depth bias toward the eye. In the plane of a part face they win each pixel.

- **Why a bias:** the two faces have other triangles, so their depths differ by rounding
  and each pixel took the one or the other.
- **Dropped:** to leave out the stock faces that lie on the part (a comparison of two
  meshes at each change, and a stock face can lie on the part for only a piece).

**Cost to change later:** one constant, `ON_MODEL`.

## #8696 - The bias is -4, and it has a reach

**Decided.** `ON_MODEL` is `constant: -4`, `slope_scale: -1.0` (was -16).

- **Why:** the bias is a step of the depth value. In the perspective view the same step is a
  longer distance in mm when the camera is further away, so -16 drew a stock top that lies
  some millimetres below a part face as if it covered the face (a stock 10 mm too low on a
  600 mm part looked right at the top). -4 is the smallest step that still gives one even
  tint in the plane of a face on each size and view of the pin (-2 left patches).
- **Limit.** Four steps of `Depth32Float` near depth 1, with `near` = 0.1 mm, reach about
  `1.2e-6 * d^2` mm (`4 * 2^-24 * d^2 / (2 * near)`), where `d` is the camera distance.
  The slope term (`slope_scale: -1`) adds a part in proportion to the distance. A zoom in
  makes the reach smaller; a zoom out makes it larger. It is not a fixed share of the part
  width. The pin's camera sits at `3.2 * width`, so the constant term is about 0.04 mm at
  60 mm, about 4 mm at 600 mm, and about 40 mm at 1800 mm. A counted review of head
  `e9e2eb1005` on Apple Metal found the 1800 mm row at 40 mm still covered the top (1,600
  of 1,600 points on the steep view) and 45 mm still tinted that view (433 points), while
  90 mm left 0 points tinted in the three views. The bare-part pin therefore uses 90 mm
  there, twice the gap that still tinted, and keeps 2 mm and 5 mm at 60 mm and 10 mm and
  20 mm at 600 mm. On the same GPU (Apple M3 Max via Metal) that 90 mm row at constant
  -4 left the top bare. With the constant at -16 the steep view of the 1800 mm / 90 mm
  row was tinted again (1,600 of 1,600; the other two views 23 and 0), so the row still
  catches that fault. The 60 mm rows and the 600 mm / 20 mm row stayed bare at -16; the
  600 mm / 10 mm row tinted (1,597, 1,600 and 257 of 1,600). The old "about 1.7 % of the
  width" line was a software-adapter reading and does not hold on that GPU. The pins
  `a_stock_top_below_the_model_top_leaves_the_top_bare` and
  `a_stock_top_on_the_model_top_is_one_even_tint` hold both ends.
- **Dropped:** a bias that does not grow with the distance (a reverse or logarithmic depth,
  or a larger near plane): it changes every pipeline of the viewport for a drawing aid.

**Cost to change later:** one constant, `ON_MODEL`.
