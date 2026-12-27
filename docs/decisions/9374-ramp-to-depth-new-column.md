## #9374 - The start of a ramp to depth in a column that no level opened

- **Choice:** on the bore side of a 2D Contour, a Ramp transition with ramp to
  depth after a Helix, Plunge or Arc entry starts its second level where the
  plain ramp there starts: the plunge height over the top of the cut (or of the
  carried stock), capped at the plane of the level link. Before, the cap was the
  floor of the level above, so the rapid ended on that floor.
- **Why:** the start plane of that case was in the code already (`from`). The
  ramp to depth had its own copy of the rule with the wrong cap. The two are one
  now, so they cannot differ again.
- **The result that can change:** the ramp of that level is longer. With a small
  leg limit and a small angle it can need more legs than the limit. The level
  then dives with its note, and a tool that does not cut at its center is refused
  by name. The plain ramp has the same limit at that level.
- **Dropped:** a second try from the plunge height over the floor above. It fits
  more jobs, but it is a new shape that no other arm has, and "ramp to depth"
  asks for a start over the top.
- **Stamp:** a salt of its own, for a ramp to depth that an entry of another kind
  goes before, inside the scope of #8398. Paths on `main` have the salt of #8398
  already, so that one cannot make them Stale.
- **Cost to change later:** one line in `contour_bore.rs` and one new salt.
