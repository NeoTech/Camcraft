# #9251: `try_push_arc` guard pins (M1–M4)

## Decision
Pin M1, M2, and M3 in `crates/motion/src/machining3d/descent_retry_tests.rs::try_push_arc_guards_are_individually_pinned`, and keep M4 (`(ap.center_cutting || l2.top >= pz - 1e-6)` on `descent_retry.rs:213`) as defense-in-depth.

## Why M4 is unreachable via `descend`
- `moves_cross_prior` (`crates/motion/src/machining2d/cross_prior.rs`) inspects `MoveKind::Feed` moves only and skips `MoveKind::Plunge` and `MoveKind::Rapid`.
- `prior_plane(lvl, a, false, z0)` returns `pz < z0`.
- For fixed `arc_radius` and `arc_sweep`, whenever `l2 = arc_from(lvl, a, pz)` is capped (`l2.top < pz - 1e-6`), the primary arc `l = arc_from(lvl, a, z0)` is capped to the exact same arc geometry and `top`.
- Therefore `clear(b, &l, z0)` and `commit_clear` produce identical verdicts for `l` and `l2` whenever `top <= pz`, so M4 cannot trigger a different outcome through `descend` alone.

## Dropped
- Constructing a mismatched synthetic `l` unrelated to `arc_from(lvl, a, z0)` just to turn M4 red, or deleting M4 from `try_push_arc` (keeping it protects against future changes to `moves_cross_prior` or `arc_from`).
