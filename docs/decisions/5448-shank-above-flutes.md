## #5448 - a shank no wider than its cutter is judged above the flutes

**What was decided**

- A new verify law, (c4), in `crates/sim/src/verify/kerf_reach.rs`, judges
  the upright shank and holder bands that law (c) skips because they are no
  wider than the cutter.
- It runs where law (c) runs, less the turned family (`Revolve`, and
  any path cut with a stated nose radius, the turning convention): a
  lathe's meridian has no column above a tip, and its own scans judge the
  cut.
- At each reach point of a cutting move, for each such band, a point q on
  the band's disc (its centre and two rings) convicts when q is in stock
  and the stock top there, before this move, stands above both:
  - the band's bottom (the tip height plus the band's `above`; on a
    leaning move, at its rim's lowest point, #1303's R·sin θ, so the
    reading carries on across the upright tolerance, #938, with no step);
    and
  - the height the flutes can clear it to: where q first came within the
    cutter's radius on this move, plus the flute length.
- The finding is a `ShankHit` (part false) and holds the post, as law (c)
  does for a wider band. Law (c)'s or (c3)'s own finding on a move comes
  first: one word per move.
- A plunge (upright, no travel in XY) is never convicted: its flutes meet
  the column at the start and clear it on the way down. Where the start
  itself stands under a column's top, the move that took the tool there is
  named: a rapid by the rapid law, a feed by this law. Read on the plunge
  it would be the stock's highest point over a hole whose own stock is
  lower (a spot drill on a floor under higher walls, or in a pocket an
  earlier operation cut), and no re-read looks at a cycle's first move.
- A band whose bottom is at or above the raw stock top is skipped, as in
  law (c).
- The prior acquittal (#5381) runs the same law again, with the stock top
  read as the lower of this operation's own rest and the prior operations'
  carried column. A later operation in a slot an earlier one cut is
  acquitted.
- A column no move has cut is read at the stock's highest point, the part's
  included, as in the column law. Where the stock under the tool stands
  lower (a floor under walls that rise above the setup's stock, a stepped
  casting), a conviction is read again against the stock and part solids
  under the band (`kerf_stock_top.rs`), with the fail-closed rules of
  #1091's re-read of a dive and the bound of #2121's re-read of a
  traverse: each column's top is the lower of the rest and the highest
  the solids stand over it (a slope at its own height there, not at its
  far end), lifted by the model excess. It
  removes only this law's own word: a move the law does not name on its
  own rest, a hit on the part and a leaning move keep their verdict, and
  every band wider than the cutter must end above the solids too, because
  the one `ShankHit` of a move may be law (c)'s.

**Why**

- Law (c) reads every band no wider than the cutter as standing "in the
  flutes' own kerf". The kerf is only the flute length tall.
- In the issue's repro, a D10 cutter with 15 of flute cuts an outside
  contour 25 deep in one level. Its D10 shank runs through 10 mm of solid
  stock for the whole loop. Verify said ok, with only #3525's advisory note.
- The rest model is a column model: a cut at height z clears the whole
  column over q, whatever the flute length. So the move's own cut cannot
  count as the shank's clearance; the entry height plus the flute length
  bounds it.

**Considered and dropped**

- Lift the kerf skip in law (c). That law samples boundary points against
  the column model, and it would then convict a same-diameter shank in
  every ordinary contour level, where the flutes did clear the column.
- Make #3525's note hold the post. It fires on depth alone, including
  levels the flutes reach, where nothing rubs.
- Put the law in (c3) `turn_cells`. Upright cells are law (c)'s.

**Cost to change later**

- One file, one call in `engine.rs`, the re-read in `prior.rs`, and the
  re-read against the solids (`kerf_stock_top.rs`, called from the app's
  `stock_top_law.rs` after verify in both frames).
  Removing the call turns the law off; no stored verdict depends on it.
