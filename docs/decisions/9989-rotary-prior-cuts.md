## #9989 point 1 - rotary shank/holder law reads credited earlier cuts conservatively

**Decided.** Wire `rest::prior_cuts`'s credited operations into `verify::rotary_hits_after`
(`crates/sim/src/verify/rotary_prior.rs`) via `rotary_law::rotary_into_after`.

Before judging the current rotary operation, each credited earlier operation in the same setup
is carved conservatively into the radial field (`Field::m`, never below `Field::p`):
- Only operations passing `rest::prior_cuts`'s `credited()` filter are read: same setup, solid
  `EndMill`/`BullNose`/`BallNose` (non-indexable), unsuppressed, uncompensated (`comps.is_empty()`),
  no pattern folders, nothing ahead of an active `Probe { set_wcs: Some(_) }`, and only under an
  exact-path post (`posted_exact`).
- Each prior cutting solid is shrunk inward on every free face by `PRIOR_MARGIN = 3.0 * ARC_FIT_TOL`
  (0.03 mm, matching `rotary_ladder_carve::SURE`) via `rotary_geom::prior_shapes`.
- Rapids, non-finite moves, `arc` moves, C-axis `rotary` moves, and moves before the first pose in
  a posed path carve nothing.
- A move turning both rotary axes carves only its endpoints. A move turning one rotary axis sweeps
  its interior only when the chord bow `radial_reach * (1 - cos(dth / 2))` stays within
  `0.5 * margin`; otherwise it carves only its endpoints.
- `stepdown_digest` digests every credited predecessor's tool (`corner`, `flute_len`, `pose`, and
  `digest_of`) and `posted_exact::term` under the scoped salt `rotary-verify-prior-cuts-9989` for
  rotary kinds other than `RotaryFlow { stepdown: Some(_) }` (which keeps its existing
  `rotary-flow-prior-cuts-7511` salt). Operations with no credited predecessor keep their exact
  prior stamp unchanged.
- `posted_exact::posted` refuses posting a rotary op that actually relied on earlier cuts
  (marked by `ROTARY_PRIOR_NOTE` only when raw stock reported a stock hit that the prior cuts
  cleared, matching #8152's `FACE_FLOOR_NOTE`) under a blending post or with smoothing enabled.
  A rotary op whose flute clears the raw stock alone is not marked and posts on any post.

**Why.** In Job 2 of #9852, a short-flute ball finish (3.18 mm) following a 20 mm-flute rough
(0.4 mm left) had 0 real metal in the shank/holder yet received 15 false `ShankHit` findings
because the radial field always started from the whole setup stock. Reusing `rest::prior_cuts`
keeps staleness, post-blend refusal, and exclusion rules in one place.

**Not changed.** `rotary_turn_law` (rapid turn check) and `rotary_first_law` (first traverse)
still read the whole setup stock on the safe side. `rotary_flute` reads the finished part `P` and
is unaffected. `rotary_hits` and `rotary_hits_in` keep their signatures.

**Cost to change later.** `crates/sim/src/verify/rotary_prior.rs`, `prior_shapes` in
`rotary_geom.rs`, `rotary_verify_cuts` in `crates/app/src/rest/prior_cuts.rs`, and the single call
site in `crates/app/src/operation/generate.rs`.
