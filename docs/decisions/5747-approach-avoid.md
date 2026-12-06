## #5747 - The opening traverse from the tool-change position is judged against 'Do not touch' items at the post

**What was decided.**
The post protection gate (`operation::avoid::live_avoid_problems`, called from the post's problem list in `posting.rs`) judges the opening traverse of each operation that has 'Do not touch' items. The law is `verify::avoid_approach_low` (`crates/sim/src/verify/avoid_approach.rs`): the height of the path's first point, read along the first move's tool axis (Z when the move states no axis), must stand at or over each protected item's highest point plus the required standoff (the item clearance plus the stock to leave, as for every other 'Do not touch' check). An item that stands higher refuses the post by name. The refusal gives the traverse height, the item's top and the clearance height that would pass, for example `the opening traverse from the tool-change position runs at Z 26.000 over an unknown X/Y and can pass within 5.00 mm of 'Do not touch' tower face #... (top Z 24.000): raise the clearance height to at least Z 29.000`. The check never moves the path or the posted G-code. It only refuses.

The law reads the plane, not a line. This is the premise of #2901 (decision #2901, `verify::first_traverse_low`): after a tool change the control does not know its X/Y, so the post sends Z first and then X/Y on one plane, and that traverse can cross any point of the setup. The cached path does not hold that traverse, because `Toolpath::seat_approach` starts the opening rapid over its own entry. So the move-by-move check (`AvoidSpec::hits_named`) never sees it. The tool tip is the lowest point of a milling tool along its axis, so the flutes, the shank and the holder add nothing to the verdict. All kinds that support 'Do not touch' are mill kinds that post in the mill order (Z, then X/Y), so the law applies to each of them.

A non-finite start, axis or item point is refused by name ("cannot judge the opening traverse ..."). It is never passed.

**Why.**
The issue showed a collision that passes: an untagged 'Do not touch' item away from the cut, with its top plus its clearance above the clearance plane, was refused neither at generation nor at post. The first-traverse law judged only the stock and the tagged fixtures, and the 'Do not touch' check judged only the cached moves. The post is the last gate before the G-code, and it already re-runs the 'Do not touch' check against the live world. So one law there covers every kind and every way the world can change after generation (a protected model that was moved, a clearance that was changed).

**Considered and dropped.**
- Moving the opening traverse up to clear the items: dropped. A silent path change is against the Prime Directive. The user raises the clearance height, and the refusal names the height to use.
- Adding the items to `first_traverse::judge` at generation: dropped for this PR. That law reads fixture boxes, and its verdict changes op stamps (a cache would read Stale). The post gate refuses the same programs, and its gate re-reads the world each time. A generation-time warning can follow as a separate issue if the earlier signal is wanted.
- Judging along a swept line from a guessed tool-change X/Y: dropped. No line is known (the #2901 premise).

**Cost to change later.**
Low. One pure law in `camcraft-sim` and one call in the post gate. A project that posted before with an item above its opening traverse is now refused until its clearance height is raised. That is the fix.
