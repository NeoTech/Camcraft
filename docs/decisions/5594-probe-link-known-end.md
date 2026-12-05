## #5594 - probeLinkSections links only from a known end (review fix on #5629)

**Decided.** In `haas.cps`, a touch (`onProbeMove`) leaves the planned end
unknown (`planEnd = null`), and so does the incremental back-off after it
(`onProbeRetreat` adds its delta only to a known start). Only an absolute
move that ends at its target makes the end known again: a rapid, a feed,
or a protected move (`onProbeGuard`), which alarms on a trip (M78, or the
position check). A touch-probe operation whose first point follows a
touch or a back-off with no such move does not run on: it lifts, indexes
and moves to its first point, and the probe goes off at its preamble.

**Why.** The review of #5629 (blocker 1, reviewer geddy-codex) showed a
contact-dependent end treated as a known one: the trip check accepts a
trip 0.5 mm off the expected face (Z17.75 for Z18), the +2 back-off then
ends at Z19.75, and the post recorded the nominal Z20 and started the next
simultaneous section from Z20 with no approach. The class is "a position
that depends on contact"; a touch is the only move whose end depends on
contact, and the back-off is the only move relative to it, so clearing the
end at the touch covers the class. `block()` already clears the end on
every other moving block.

**Dropped.** (1) Keep the planned trip and widen `LINK_TOL` to the trip
tolerance: the error is not bounded by `LINK_TOL`, and the post cannot
know the tolerance a later check uses. (2) Read the trip back in macro
variables and link from it: the post writes the program before the trip
exists. (3) Refuse the program: an unlinked section is a safe, posted
program, so a refusal would only take a working output away.

**Cost to change.** Small: one assignment in `onProbeMove`. A stream that
ends a probe operation on a back-off now lifts before the next operation
(as with `probeLinkSections` off); a stream that ends on a protected
move (the test streams of `ab_probe_armed.rs` do) links as before.
