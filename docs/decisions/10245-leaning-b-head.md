## #10245 - Check leaning lines of lone and C-paired A/B rotaries

**What was decided.**

- `fixture_posted_turn::readable` no longer exits early when `pair(m)` is `None`: whenever a path leaves zero (`leans(path)`), it calls `poses_read(m, path, joints)` and wraps any refusal with the same `"a fixture that rides the part is not judged: ..."` text.
- When `pair(m)` is `None` (for example a lone B head or a C table under a B head), `poses_read` computes each move's angles from canonical `cl::axis_to_angles` (`letter_poses`) when `joints == true` or `a_alone` when `joints == false`, and checks every `"A"` rotary (`[x, 0, 0]`) or `"B"` rotary (`[0, 1, 0]`) whose `rotary_line` is `RotaryLine::Leaning`.
- When `pair(m)` is `Some((a, b))`, the existing `!track.has_pair()` early return stays unchanged (#10211).

**Why.**

- Without an A/B pair, `pair(m)` returned `None`, so both `readable` and `poses_read` skipped leaning checks for a lone B head or a C table under a B head even when `Chain::solve` wrote B angles using canonical `axis_to_angles`.
- Checking `"A"` and `"B"` rotaries via `letter_poses` / `a_alone` covers both riding and standing fixtures (and `fixture_clearance::steel_not_read`) without changing how A/B machines without a pair nest behave under #10211.

**Dropped.**

- Removing `!track.has_pair()` from the `pair(m)` branch: that would alter existing #10211 behavior for A/B machines that lack a pair nest.
- Checking `"C"` against `[0, 0, 1]` in `poses_read`: leaning part-turning rotaries belong to index-swing checks rather than head-pose checks.

**Limits.**

- Non-`chainAngles` posts (`joints == false`) still use `a_alone` (`head = 0.0`), because they only command A.

**Cost to change.**

- Small: two functions in `crates/app/src/fixture_lean_line.rs` and `crates/app/src/fixture_posted_turn.rs`.
