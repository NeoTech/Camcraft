# 8894 - a new 2D Pocket starts with a stepover its tool accepts

## #8894 - the seed reads the check, for new operations only

**What was decided.** `seed_for_tool` gains one more seed,
`seed_pocket2d_stepover_for_tool` (`operation/pocket2d_seed.rs`). For a new
2D Pocket it tries three candidates in turn and keeps the first one that
`waterline_reach::check` accepts: the seed held to the tool diameter (the
planner's reach for Auto; `EM-0200-2FL` passes `check` at 3.0 mm but the
planner refuses it), the seed capped at the row limit, the seed capped at the ring limit (and at half the diameter).
Capped values are rounded down to the micrometre. If none is accepted (a
tool with no usable diameter is not asked), the seed stays and generation
refuses it by name as before. `BB-0600-R1` starts at 2.000 mm; `EM-0600-4FL` stays 3.0 mm.

**Why.** Under Auto the limit depends on the stepover itself (rings at half
the diameter and under, rows above it), so a clamp to the row limit can put
the value back in the ring tier. Asking `check` itself is the only way that
cannot drift from the refusal. It also makes the law a property of the
catalog, not a number per tool.

**Not changed.** `seed_params` (3.0 mm for the kind) is untouched, so a
retype or a loaded project keeps what it had; no saved file changes and no
stamp is added, because the seed only runs where an operation is made for a
tool. #8540's refusal text and limits are untouched. Set stepovers plan as
before (`a_set_stepover_plans_as_it_did`).

**Relation to #8860.** #8860 clamps the 3D Pocket, Rotary Offset and
Multi-Axis Rough seed in `waterline_reach.rs` and returns early for the 2D
Pocket. This one covers the 2D Pocket only, in its own file, and shares
`limit`, `floor_um` and `check`. `seed_for_tool` calls #8860's first, then
this one, so no seed is clamped twice.

**The seed reads the kind's own start: Auto, rest machining off.** It runs
before the caller's own values. An MCP `add_operation` that gives a strategy
and no stepover can thus still be refused by name: a flat 4 mm mill starts at
3.0 mm, and Waterline takes 2.0 mm at most. `main` does the same. The refusal
names the limit, and nothing unsafe posts.

**Considered and dropped.** Clamping to a fixed number per tool (drifts from
the check); changing `seed_params` to a smaller start for every tool (moves
`EM-0600-4FL`, which the issue keeps at 3.0 mm).

**Cost to change later.** Trivial: delete the call and the file.
