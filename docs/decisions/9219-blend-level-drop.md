## #9219 - a blend fillet's level drop feeds through the corner it left

**Chosen.** When offset rings blend the corners, a level-change
stand-in rapid stops at the plunge height over stock those fillets
left standing inside the pocket. When that height is already the
traverse plane, the rapid is left out and the plunge feed covers the
whole drop to the previous floor. Blend off stores no blend region,
so the rapid stop stays the plunge height over the previous floor.

The corner a fillet pulls away from is not cut. The cut area is not
the blend-off area. That rest is the fillet.

**Why.** The reported move rapided from the hop (Z27) to Z18 at the
fillet point, then plunge-fed to the previous floor (Z16). Z18 is
that floor plus the plunge height. The sharp corner is not on the
path, so stock there still stands at the top, and the verifier names
the rapid. The same job with blend off has no rapid in stock.

**Dropped.**
- To raise every blend plunge to the stock top. A usual load with
  blend already posts, and a column the cuts have cleared can still
  rapid.
- To use the plunge-law disc proof as the trigger. It is stricter
  than the verifier and would feed drops the verifier allows.
- To raise the stop that the later-rapid check reads. That throws
  away the fed plan and keeps the rapid.

**Not covered.** The fillet rest stays. No reading claims the cut
area equals blend off. The issue's wider job scan was not re-run.
Contour and bore lifts are unchanged except that a rapid already at
its stop is not posted.

**Cost to change later.** Low: `machining2d/blend_rest.rs`, the
stand-in in `ladder_links.rs`, and the stop check in
`start_plane.rs`, with the pin
`pocket_blend_level::offset_rings_blend_level_drop_does_not_rapid_through_standing_stock`.
