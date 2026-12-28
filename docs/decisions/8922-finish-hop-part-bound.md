## #8922 - A lowered 3D Finish hop rides over the part bound that Verify reads

**Decided.** The hop ceiling of 3D Finish (`finish_links.rs`) is now the higher of
two bounds: the stock with the holder bands (#5837, #8959), and the part bound of
Verify's second read of a lateral rapid. That bound is the highest vertex of each
part facet whose plan comes within the tool radius of the hop. It has a name of its
own now, `verify::part_capsule_top`. Verify does not change: it accepts nothing new.

**Why.** The planner tested the part with the true ball, and Verify reads whole
facets. On a slope of two facets the far corner of the facet held each hop, so the
planner made a program that the post refused. The planner can read the coarser
bound at a small cost, and no rapid is judged more loosely.

**Dropped, for the maintainers to choose.** A tighter bound in Verify. The holder
bands already read a facet at its highest point over the strip that they sweep
(`top_over`, #8959). The same read for the tip would clear these hops at their old,
lower height, and also low hops of Drill beside a long facet. It is a small change,
but Verify would then accept rapids that it holds today. That is not a decision
for this fix.

**Cost.** Beside a long facet a hop is higher than the part needs, up to the
clearance plane. A finer mesh gives lower hops. Each saved 3D Finish reads Stale
one time (the scoped salt).

**Not covered.** The part under a wide holder band (`bands_clear_part`): the
planner does not read it, so Verify can still hold such a hop. A hop with an
explicit Retract: it keeps the height that the user gave, and Verify judges it as
before. Hops of other operations: their planners do not change.
