## #6168 - Rotary Offset refuses when stock stands and no level beside the model cut

**What was decided.**

1. *The rule.* Rotary Offset uses the 3D Pocket ladder in the unwrapped
   frame. The run refuses by name only when all four hold: the ladder's
   `NO_LEVEL_ON_MODEL` note is present; the stock's radius is more than
   0.05 mm past the part's max radius; an interior station of the
   part's OUTER skin (not an end cap) sits more than 0.05 mm under that
   max; and no
   developed feed goes below that max, so the recess is not cut. A
   sleeve around a constant-radius bar is stock above the skin. The
   levels above clear it, the note stays, and the run reads ok. The
   sentence is the app arm's: the note, then "so the stock beside the
   model stays standing - use a smaller tool, or pick the area to
   clear". The error is `GenError::Invalid` with the moves as a ghost.
   The wrapped entries ghost the world path. The developed entry ghosts
   the path it returns.
2. *Where.* The check is in `multiaxis::rotary_uncut`, after the ladder
   and after the world exit. The ladder still does not refuse by itself:
   it does not know the stock. The app's 2D `stock_beside` is the wrong
   reading here. The unwrapped stock beside the model is an interior
   recess the developed feed never enters, under a stock radius past
   the part's max.
3. *What stays ok.* No stock, or stock that does not stand past the
   part, keeps the note and returns ok. A constant-radius bar with a
   larger stock sleeve keeps the note and returns ok, also when it is
   a tube whose bore steps (review of PR #6381): a vertex counts as
   outer skin only when no facet that reaches the floor lies past it on
   its own radial ray. The facet's vertices are judged, not the hit
   point, so a coarse outer wall's chord still covers the bore. The ray
   starts 1e-6 of the station span to each side of the vertex, never on
   its station, and the vertex is open when either side is open: a
   square-walled groove's floor vertex sits on the rim station, where
   the outer wall's top edge would graze the ray and cover it (second
   review of PR #6381). Dropped: exclusive edges in the hit test, which
   would also let a ray slip between two facets of a real wall. A recess the
   feed does enter stays ok. A partial skip, where a level beside the
   model still cuts, never carries `NO_LEVEL_ON_MODEL` and stays ok.
4. *Cache.* `operation/stamp_6168.rs` salts a Rotary Offset
   (`rotary-uncut-6168`). No other kind's stamp moves.
   `GENERATOR_OUTPUT_VERSION` stays 6. The committed
   `examples/catalog/multiaxis/wrapped/wrapped.camproj` is not rewritten.
   Its Wrap rough cache therefore reads Stale. Contour and Parallel stay
   Ok. A fresh generate of that Wrap rough refuses by the sentence above
   (6 mm tool, 0.3 mm leave, stock past the 10 mm skin) and ghosts the
   wrapped path. The posted `wrapped.nc` is still the program from before
   this refusal. The ignored heavy `regenerates` and `rebuilds` of this
   case still expect every operation Ok and a matching NC, so they fail.
5. *Issue stays open.* That leaves done-means item 2 of #6168 ("refused
   and its case updated") unmet, so this PR is `Part of #6168`, not
   `Fixes` (review of PR #6381). The case update is still to do: either
   a rough tool small enough to enter the groove (that needs a tool and
   feeds from a cited source), or a switch to `expect = "refusal"`.
   Dropped for now: turning the case into a refusal here, because that
   removes the catalog's only posted A-axis program.

**Why.** A result that leaves the stock cylinder standing at every
level beside the model must not read ok (Prime Directive). #6156
refuses that case for 3D Pocket and Multi-Axis Rough and leaves Rotary
Offset as this follow-up.

**Considered and dropped.**

- Calling `open_side::uncut_beside` from the Rotary Offset arm. That
  test is a 2D silhouette. The unwrapped stock is a radius.
- Refusing inside the ladder. The same ladder serves a part whose
  stock is its own skin, and those levels above the model are the cut.
- Refusing on the note plus an outer stock radius alone. That also
  refuses the allowance sleeve around a constant-radius bar, whose
  levels above the skin are the cut.

**Cost of a change.** The 0.05 mm margin is the app's wall margin. A
different margin, or a refusal that also fires when the stock is the
part's own radius, changes which runs read ok.
