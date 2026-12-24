## #8510 - Wire EDM slug check reads remaining stock without re-adding the part

**Decided:** In `crates/sim/src/verify/wire/slug.rs` (`scan`), when `s.stock` is `Some(st)`, `material` is `st.clone()` instead of `s.part.union(st)`.

**Why:** `wire_verify::model_sections` subtracts every earlier wire cut from `s.stock` via `cut_stock`. Unioning `s.part` back into `st` restored removed material inside an earlier opening, so an untabbed captured cut running fully inside that opening appeared to free a piece and posted while cutting only air. Reading `st` directly reports `NothingFreed` (`the cut frees no material`) for both an inner cut and a duplicate copy in the same opening.

**Dropped:**
- Only skipping `s.part.union(st)` when `priors` is non-empty: a single formula (`st` when stock is stated, `s.part` only when no stock is stated) matches the physical plate without branching on prior-cut count.
- Changing `a_correct_die_and_a_correct_punch_pass_and_name_the_piece_they_free` to ignore the second cut: instead, the test now runs the die and punch in separate documents because both share the same 40 x 20 mm opening.

**Cost / Change later:** One line in `slug.rs`. Wire NC goldens are unchanged. No file format or parameter change.
