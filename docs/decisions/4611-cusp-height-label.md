## #4611 - Label the 3D, rotary and 5-axis finish value Cusp height

**What was decided.** The visible label of the surface-finish value is
"Cusp height" on 3D Finish, the 5-axis kinds (Contour5D, Parallel5D, Flow5D,
RotaryFlow, Swarf, the shared swarf editor and the rotary twin editors) and
the rotary finish kinds that use the scallop law. The label stays "Tolerance"
on 2D Contour, 2D Chamfer, Bore, drilling/holes, probe, wire and turning
pages. It also stays "Tolerance" on the three verify-budget-only kinds:
Rotary Offset, Multi-axis rough (MultiAxisRough) and Multi-axis contour
(MultiAxisContour). Each renamed row gets a short hint: "surface finish: the
highest ridge left between adjacent passes, by the scallop law". Hints that
named the old label now name the cusp height. The verify-only kinds keep
their earlier hints: "the verify budget: the swept envelope is judged
against the model within it" (Rotary Offset, Multi-axis rough) and "the
verify budget: it authors nothing here - the envelope scan measures the
chain-riding path against it" (Multi-axis contour). The project key
`tolerance`, every parameter name, MCP schema and serialized data stay
unchanged.

**Why.** In the renamed kinds the number is the maximum cusp height that the
scallop law leaves between adjacent passes: the generator reads it through
an Auto stepover or a level or station drop. A reader who sees "Tolerance"
expects the chord-fit error of a 2D contour and cannot see the finish
control. In the three verify-only kinds no scallop law reads the value and
it sets no pass spacing: it is the verify budget alone (the envelope or
chord allowance), so "Tolerance" and the earlier verify-budget hints stay
honest. In 2D, chord tolerance is the correct trade term, so that word is
kept there.

**The rule for the class.** Show "Cusp height" only where the generator reads
the value through the scallop law (an Auto stepover, or a level or station
drop). Keep "Tolerance" and the earlier verify-budget hints on every other
kind.

**What was considered and dropped.** Renaming the stored key or the
parameter name was dropped: it would change project files and MCP schemas
for a wording fix. Renaming the 2D, hole, probe, wire and turning labels was
dropped: their values are real chord or verify tolerances. Renaming the
three verify-only kinds (Rotary Offset, Multi-axis rough, Multi-axis
contour) was dropped on review: their hints would claim a scallop law that
does not read the value.

**Cost to change later.** Low. The labels and hints are UI strings in six
files; the pinning tests are `every_field_lives_on_exactly_one_section` and
`rotary_flow_page::the_flow_passes_tab_draws_the_axis_group_the_band_rows_and_the_guide_hint`.
