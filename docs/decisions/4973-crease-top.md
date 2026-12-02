## #4973 - Corner and Pencil read the programmed Top

**Decided.** `crease::rests` refuses a ball center whose tip is above
`top_z + tolerance`. This is the same window test that Geodesic uses in
`geodesic::resting`.

**Why.** The crease pair checked only `bottom_z` and `clearance_z`. A
concave crease above Top got a pass. Geodesic already refuses such a tip.
The two families now read the same window.

**Dropped.**
- `params::above_ceiling` (named in the issue). It is not on `main`: the
  #4755 change that adds it has not merged. A copy of the inline test of
  Geodesic is the smallest change. When `above_ceiling` lands, the two
  call sites can use it.
- A test without the tolerance (`tip > top_z`). Geodesic uses the
  tolerance band. One rule for the two families is better than a stricter
  rule for one of them.

**Cost to change.** One line in `crease::rests`.
