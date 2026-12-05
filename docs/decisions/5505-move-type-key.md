## #5505 - The move-type key card

Part of #4245 (revD slice 11). Decisions taken without the maintainer:

- **Kinds listed: Feed, Plunge, Rapid.** The path model has three move
  kinds (`MoveKind`). It has no Lead kind: a lead move is a Feed move. The
  revD mockup shows a Lead row; a Lead row would name a colour that no line
  has, so it stays out until a Lead kind exists. Dropped: a Lead row with
  the feed colour.
- **Line patterns: all solid.** The view draws every path line solid
  (`path_lines`). The revD Rapid sample is dashed. The key must say what the
  view draws, so each sample is solid. Dashed rapid lines are a view change
  (shader) and stay out of this slice. Dropped: a dashed Rapid sample.
- **One predicate for shown paths.** `path_overlay::path_shown` serves both
  the lines and the key, so the key lists a kind only when a line of it is
  drawn (selected path, or Show all toolpaths, and not hidden).
- **Heights key wins.** The move key has no rows while the open
  operation has height planes, so the two cards never stand together and
  they share one place.
- **Direction arrows (#2261).** They are scene geometry that moves with the
  camera; the card is a screen overlay at the margin (hover only, so the
  viewport under it keeps its pointer), as the heights key. A guarantee
  that no arrow ever lies under the card is not possible for a card at a
  fixed place; the fit view leaves the part clear of the top-left margin.
- **Cost to change later.** Low: view state only, no document, toolpath or
  G-code change. A Lead row needs a Lead move kind in the path model first;
  dashed Rapid needs a path-line shader change; the card is one module
  (`move_key.rs`) and one predicate (`path_overlay::path_shown`).
