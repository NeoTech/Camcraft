## #4324 - Path kernel: the order stage starts a ring with two near vertices

**What was decided.** The fig8 pocket with Pass start Inside was refused
because a ring holds two vertices within `KERNEL_TOL`. A reversal that
keeps the first vertex as the start, or a restart at the second of the two,
put a vertex at the end that is the start point again. `Curve::checked`
refuses that as `REPEATED_START`, and the order stage hid the reason
behind `NOT_REVERSIBLE`.

- The order stage now restarts and reverses a closed curve through one
  helper, `closed_from` (`crates/pathkernel/src/order/stage.rs`). When the
  constructor refuses a start with `REPEATED_START`, the start moves back
  to the vertex before. It moves only while that vertex is within
  `KERNEL_TOL` of the asked start, so the start point is the same point by
  the kernel's measure. No fallback record is written: the asked start is
  kept within the tolerance.
- In the walk, a tried start vertex that no constructor accepts leaves the
  list of tries. The curve is refused only when no tried vertex can start
  it.
- `NOT_REVERSIBLE` now names the constructor's reason as a refused try
  (`Refusal::after`), so the inner reason is visible.

**Why.** The near pair is valid geometry from the guide stage (an exact
arc cut in short chords). A start that moves by less than the tolerance
changes no cut. The rule stays in the order stage, as the brief asks.

**Dropped.**
- Merge or drop the near vertex: that changes the points of the curve, and
  law 3 (`Curve::same_cut`) refuses any change of the points.
- A fix in the guide stage (no near pair in a ring): a larger change in
  another stage, and the guide's canonical rotation can make the same pair
  at the closure. It can come later; the order rule then does nothing.
- A named fallback to a far start: not needed for the fig8 case. A start
  that moves farther than the tolerance is still refused by name.

**Cost to change later.** Small: one helper in the order stage.
