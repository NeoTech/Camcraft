## #3331 - Turning start and exit points, slice 4

**Decided.** Part, Form Turning and Boring use the existing
`PickCapability::Meridian`, Geometry rows and `edit_operation` command.
The first feed starts at the stated model point and the last feed ends at
the exit. A pick that cannot be reached gets a refusal with the operation
and role. An empty pick list returns the native path directly.

- **Part.** The radial plunge and withdrawal stay at the generated kerf
  centre. The blade keeps both flanks, the selected piece and its back
  stock. The final kerf scan still reads the entire path.
- **Form Turning.** The crown enters at the first generated valley and
  leaves at the last. Its axial centre and deepest radius stay fixed.
  The existing profile scan judges the finished crown.
- **Exterior links.** A different Z adds an axial transfer at the stated
  radius, outside the stock. Each rapid changes one meridian coordinate
  at a time. The air check extends to the larger of the part and stock
  radii plus the operation tolerance, and past the free face by half
  the tool width. This conservative envelope can refuse space beside a
  local step. The radial cutting band stays at its original station.
- **Boring.** At the bottom or top of the generated ride the user can
  choose a radius between the centred bar nose and the wall. At the
  centred nose radius the user can choose a station along the actual axial
  approach or withdrawal. The native radial plunge and ride still cut the
  wall. The meridian verifier reads every withdrawal and a centred axial
  entry feed as the rapid it replaces. These moves get no stock-removal
  credit in that check. The check reads the full nose, head and shank,
  the part and stock, and prior cuts including the actual drill radius
  and tip cone. The existing holder checks still run.

The bushing example exposes the difference between nose and head clearance.
With the finish pass ending at Z58, the bar head meets raw stock at
Z58.5 during the selected withdrawal. Extending the test copy's pass to
the mouth at Z60 clears the head. At the finished wall, a point on a
0.4 mm nose sweep can measure 0.40000000000000036 mm from the prior feed.
The check allows coordinate-scaled roundoff only on the boundary of the
bar's own completed nose sweep. The pilot and body tests stay strict.

The cutter check encloses the full insert profile on each selected link.
It tests the resulting spans continuously against a fixed fixture box or a
spinning chuck envelope, and repeats the check against live fixtures at
post time. Enclosing a crown in a box can refuse a close fixture beside
the arc. Model X and Y must describe the approach side of the fitted
spindle in its model-X meridian plane. The two Geometry coordinates X and
Z imply that plane's Y. MCP uses the same convention when Y is zero.
An explicit nonzero Y must lie on the plane.

**Why.** These three operations share pick storage and commands. The
blade, crown and internal bar need different clearance proofs. Keeping
the native cutting stations preserves their different cutting envelopes.

**Dropped.** An axial cutting feed with the blade or form gauge can widen
the kerf or change the crown. An arbitrary diagonal inside a bore has no
proven pilot or body clearance. A bore with no distinct radial connection
cannot use that connection for a pick. Threading keeps its own start law.

**Cost to change.** More bore positions need a new proof of the entire
approach and withdrawal. The evidence for this slice uses generated moves
and software posts. No machine trials were performed.
