## #8510 - Wire EDM slug check reads remaining stock without re-adding the part

**Decided:** In `crates/sim/src/verify/wire/slug.rs` (`scan`), when `s.stock` is `Some(st)` and `!job.burnout`, `material` is `st.clone()` instead of `s.part.union(st)`, and after the section loop, if no height had material (`!reported`) and the job is not a burnout, `out.flag` is set to `WireFinding::NothingFreed` at the first section's `z`. Burnout cuts (`job.burnout`) keep `main`'s `s.part.union(st)`.

**Why:** `wire_verify::model_sections` subtracts every earlier wire cut from `s.stock` via `cut_stock`. Unioning `s.part` back into `st` restored removed material inside an earlier opening, so an untabbed captured cut running fully inside that opening appeared to free a piece and posted while cutting only air. Dropping the union alone allowed a thin-rim stock wholly consumed by an earlier cut's kerf to leave `material` empty at every height, so `scan` skipped every section and posted with an empty gate (even regressing a tabbed second cut that `main` refused). Reading `st` directly and refusing any non-burnout closed cut where no height had material reports `NothingFreed` (`the cut frees no material`) for an inner cut, a duplicate copy, and thin-rim captured or tabbed cuts. Keeping `s.part.union(st)` for `job.burnout` preserves `main`'s `Core` and `TabsDoNotHold` findings in `judge` when remaining stock holds none of the part, so no check gets looser without the maintainer's word.

**Dropped:**
- Only skipping `s.part.union(st)` when `priors` is non-empty: a single formula (`st` when stock is stated, `s.part` only when no stock is stated) matches the physical plate for non-burnout cuts without branching on prior-cut count.
- Dropping `s.part.union(st)` for burnout cuts too: that stopped `judge` from reporting `Core` and `TabsDoNotHold` when remaining stock held none of the part (32 of 96 sim-level rows in review), making a check looser.
- Keeping the empty-material skip silent after the section loop: a stock that earlier cuts leave empty must be refused by name (`NothingFreed`), not read as "nothing to judge".
- Changing `a_correct_die_and_a_correct_punch_pass_and_name_the_piece_they_free` to ignore the second cut: instead, the test now runs the die and punch in separate documents because both share the same 40 x 20 mm opening.

**Cost / Change later:** Small change in `scan` in `slug.rs` (non-burnout material formula plus the post-loop `!reported && !job.burnout` refusal). Wire NC goldens are unchanged. No file format or parameter change.
