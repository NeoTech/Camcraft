## #5675 - The replay timeline keeps its finite prefix when the sum would overflow

**Decided.** `sim::script` adds each connector, move window and dwell to the
running sum through one check (`finite_sum`). The first addition that would
make the sum infinite or NaN stops the build: the segments before it stay,
`Script::truncated` is set, and a `tracing::warn!` names the operation. A
program is listed in `Script::ops` only if one of its windows is kept
(connector or move).

Review fix (change request on `d1dee48f7`): the sum meets travel and dwell
in machine order. Each move's dwell (`move_dwells`, the old anchor rule) is
added right after that move's travel, and the move window (travel, then
dwell) joins whole or not at all. Thus a dwell before an overflowing move
stays, and an overflowing dwell drops its move and every later move. The
separate dwell pass after all moves is gone.

`Script::at` reads a non-finite time as the total, without a call to itself,
so a hand-made script with a non-finite total cannot recurse. The play bar
text for an empty truncated timeline now says "too many moves or too long to
time".

**Why.** The Prime Directive asks for a clean refusal or an incomplete result
with a diagnostic, not a stack overflow. The finite prefix is correct: each
kept window is the time of a real move. `truncated` already means "the build
stopped early, the UI must say so" (the segment cap), so the display and the
stock play read the same flag with no new field.

**Dropped.** A `Result` from `script`: it changes each caller (UI, app
tests, stock play) for inputs that are far outside any machine envelope.
Clamping the sum to `f64::MAX`: it gives windows with a wrong length, a
silent wrong answer. A second flag for the overflow: one flag, one meaning
("incomplete") is enough for the display; the log tells the cause. For the
review fix: keep the travel of the move whose dwell overflows, with no
dwell - the segment would say "no dwell" where the program has one; and
refuse the whole operation - it throws away a correct prefix, and the
connector and move stops already keep one.

**Not covered.** The clearance rapid of #5597 (`ClearanceRapid::secs`) is not
on `main`. When #5597 merges, its legs must join the sum through
`finite_sum` too.

**Cost to change.** Small: two helpers and two call sites in
`crates/sim/src/sim.rs`.
