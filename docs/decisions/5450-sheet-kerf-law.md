## #5450 - Exact chord crossing test in `sheet::laws::kerf_law`

- **What was decided:** Replace the fixed `0.25` mm point-sample loop in `crates/motion/src/sheet/laws.rs` (`kerf_law`) with an exact chord-vs-`forbidden` boundary crossing split (`chord_crossings` and `chord_enters`). Precompute the bounding boxes of `forbidden` edges once per call, fail closed on non-finite chord points, test endpoints, and test the midpoint of each sub-interval between boundary crossings. Keep `STEP = 0.25` for `cover_law`.
- **Why:** A fine kerf (such as a `0.2` mm laser kerf, `r - tol = 0.075` mm) produces a forbidden band narrower than `0.25` mm around thin neighbour features or sharp tips. That band can sit strictly between consecutive `0.25` mm samples, letting a lead, lit cut, or corner loop cross a part feature without refusal. Testing every crossing sub-interval removes the width threshold for plasma, waterjet, laser, and sheet corner loops together.
- **Considered and dropped:**
  - Scaling `STEP` by `kerf` and `tol`: still depends on a finite step and leaves razor-sharp tips or narrower features unchecked, and requires changing `kerf_law`'s signature.
  - Calling `Region::clip_polyline` inside the chord loop: allocates a fresh edge vector per chord and skips zero-length chords.
  - Adding a segment intersection API in `crates/geometry`: unnecessary cross-crate API change; `crates/motion` already owns `kerf_law` and `sheet::remnant::reaches`.
- **Cost to change later:** Local to `crates/motion/src/sheet/laws.rs`; one function, no schema or API change.
