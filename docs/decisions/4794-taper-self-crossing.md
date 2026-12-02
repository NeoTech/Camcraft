## #4794 - Wire EDM taper: the leaning wire path is judged against itself

**Decided.** Each section of a tapered Wire Contour (the programmed plane
first, then the seven sections above it, as #4762 set) is judged against
itself, in `crates/motion/src/wire_edm/taper/crossing.rs`.

1. Two sides of a section that are not neighbours and that meet are
   refused by name. "Meet" is a crossing, or a distance of `PATH_TOL`
   (10 nm) or less. This holds under the mitre rule and under the cone rule.
2. One crossing is permitted to exist: the corner loop of the cone rule.
   The law knows it by one property: every vertex between the two sides
   leans from one top-plane point (the pivot).
3. A corner loop is always between the section's path and the top path.
   Thus it is in the product where the product grows downward: a punch
   with a positive angle, a die with a negative angle. On the other two
   combinations it is in the waste, and the cut is accepted.
4. A corner loop in the product is measured. Its depth is the largest
   distance of its vertices from the lines of the two sides. A depth above
   `COVER_TOL` (2 um) is refused by name, with the corner and the depth.

**Why.**

- The issue's neck case has no proper crossing. The lower sides of the
  neck touch end-on and lie on one line. An exact segment test depends on
  the last bit of the coordinates. The 10 nm distance test does not.
- The issue asked for a law that tells a waste loop from a product loop.
  A loop at a sharp corner is as deep as the lean (0.629 mm in the pin).
  That is a gouge. The same loop on the waste side removes scrap only.
- A tessellated round makes a loop at each facet turn (0.2 um for the 3
  degree facets of the test profile). A zero tolerance refuses each die
  with a round corner that narrows downward. `COVER_TOL` is the tolerance
  that the cover law already uses for the facet turns of a round, so the
  two laws agree on what a facet is.

**Considered and dropped.**

- An exact crossing test only (`planes::meet`). It does not find the
  issue's own case reliably, because that case is a touch.
- A winding-number test of the loop region. A closed neck and a waste
  corner loop have the same winding number, so it cannot tell them apart.
- A product-side test from geometry (a probe point in the loop). The sign
  of the angle and the side give the same answer with no extra tolerance.
- A loop that spans more than one pivot, accepted when it is small. No
  size limit separates a short neck from a collapsed round reliably.
- A full kerf law on each section (two stretches nearer than the kerf
  width). It is a larger change than the issue asks for. It can come later.

**Known limit (a refusal, never a wrong cut).** Under the cone rule, a
tessellated round whose lower radius is less than about half of its top
radius makes sides two apart cross. Rule 1 refuses that cut, also when the
loops are in the waste. The workaround is a smaller taper or a larger
corner radius.

**Cost to change later.** The law is one private function with one call
in `planes::judge`. The two refusal texts are pinned by three tests in
`taper/planes_tests.rs`. A different depth tolerance is one constant.
