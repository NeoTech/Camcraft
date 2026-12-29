## #9660 - refuse a positive feed below the post's output step instead of writing F0

**Decided.** In the fourteen posts updated by #9426 (`carvera`, `doosan-dnm`, `fanuc`,
`fluidnc`, `grbl`, `grblhal`, `linuxcnc`, `mach3`, `mazak`, `sinumerik`, `sinumerik-810m`,
`tinyg`, `tormach`, `tormach-plasma`), when a positive feed rounds to `0` at the post's
output step (`0.001 mm/min` in mm, `0.01 in/min` in inch):

- `ff()` emits one refusal via `msg()` (or `refuse("tinyfeed" + opName, ...)` in
  `tormach-plasma.cps`) naming the post stem, the feed value in mm/min, and the output step
  (`0.001 mm/min` or `0.01 in/min`), sets `belowStepFeedRefused = true`, and returns `""`.
  A stated non-positive feed (including mm feeds `< 0.0005 mm/min` quantized to `F 0` by
  `cnc.rs`) is refused the same way.
- Following `haas.cps` (`#3695`), `fw()` (and `feedWord()` in `tormach-plasma.cps`)
  returns `""` when feed is omitted and `null` when refused. Every move, arc, probe, and
  cycle caller skips emitting the block on `null` (and cycle callers swallow expanded hole
  moves) so neither the app nor the standalone `post` CLI writes a move without `F`.
- `crates/post/src/post/rotary_a.rs` checks `Number(h.feed(...)) > 0` instead of `!== "0"`.
- `tinyg.cps` keeps `"rounding"` in its refusal message so `tinyg_post.rs` continues to match.
- `haas.cps` is unchanged (it already refuses below-step feeds since #3694/#3695).

**Why.** #9426 kept three decimals in mm, leaving two silent `F0` paths: inch feeds below
0.005 in/min (two-decimal inch branch) and mm feeds below 0.0005 mm/min (three-decimal mm
branch). Under the Prime Directive, a cutting feed that cannot be represented at the post's
step must be refused by name rather than posted as `F0`.

**Dropped.**
- Changing `haas.cps` (already refuses).
- Changing `mach4.cps` / `centroid-mill.cps` (tracked separately by #9785).
- Changing lathe posts (`feedWord()` already refuses zero F words since #9426).
- Changing the inch decimal precision (keeps the shipped #3690 two-decimal inch step and
  refuses below it).

**Cost to change later.** Low: one `Number(s) === 0` branch inside each post's `ff()`.
