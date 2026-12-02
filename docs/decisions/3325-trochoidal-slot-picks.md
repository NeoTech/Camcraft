## #3325 - Trochoidal Slot start and exit points

**Decision.** The start pick selects the end that holds the entry bore. The
exit pick selects the end that holds the final cap. An exit-only pick places
the bore at the opposite end. When both picks select the same end, generation
reports the conflict and names the end where the cap belongs. The Lead in /
Lead out tab uses the shared typed and viewport pick controls and seeds new
points at the authored ends. Reach and refusal coordinates use model X and Y
even when generation runs in a rotated work coordinate system.

**Why.** Either direction uses the same bore, loops, and cap planner. Ordering
the two endpoints before planning preserves climb sense and runs the existing
containment, engagement, crossing, lifted-return, and post checks. The reach
calculation shares the Slot's distance rule and uses the trochoid's actual
cutter-center band, including an explicit loop width. A picked bore requires
a centre-cutting tool. With both picks clear, generation uses the original
endpoint order and tool checks.

**Alternatives and cost.** Reversing emitted moves would require redesigning
the bore and returns and proving engagement again in the new cutting order.
Accepting two picks at the same end would require a new path that brings the
tool back after the cap, together with its own clearance and posting checks.
The chosen endpoint rule keeps the existing project and MCP pick fields.
