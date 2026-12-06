## #5775 - The fixture check and the NC simulation say when the spindle housing was not checked

**What was decided.** When the machine of an operation's setup does not
state both the spindle body diameter and the spindle body length, and that
setup has workholding steel (tagged fixtures, or the table derived from the
machine), the verification report adds one not-judged line. The line names
the machine and the operations whose fixture check ran without the spindle
housing. The external NC simulation adds the same statement to its notes
when it judges fixtures without the housing. The line never blocks the post
and never changes a verdict: the tool, shank and holder checks are the same
as before, and a stated housing is judged as before. One helper,
`fixture_struck::housing_of`, now reads the housing for the fixture check,
the coverage line and the NC simulation, so the three cannot disagree.

**Why.** The fixture check silently left the housing out when a dimension
was missing (the shipped PICOMAX 55 profile states neither). A clear result
then covered the tool assembly only, and nothing said so. The Prime
Directive asks for a visible statement of what was not judged. The
not-judged line of the verification report is the existing non-blocking
channel that the post, the script API (`verify`) and the status line read.
The notes of the NC simulation report are its own not-judged channel.

**"Near workholding".** With an unknown housing size there is no honest
distance test: any radius would be an invented dimension. The line is given
for each operation whose setup has workholding steel at all. This says more
than a distance test would, never less.

**Milling spindles only.** The line and the note are given only for a
mill or a mill-turn (and for no machine, which reads as the default
mill). A plasma, waterjet, laser or EDM head and a lathe turret have no
spindle housing to be missing; a line there would be noise (the quick
gate showed it in `mcp_plasma` and `plasma_gate`).

**Considered and dropped.**
- A default housing size: invents machine dimensions; refused by the issue.
- Blocking the post: the issue asks for a coverage statement, and the
  section-start stop of the post already asks the operator for clearance.
  A block would refuse every program on the shipped PICOMAX 55 profile.
- Adding dimensions to `fehlmann-picomax55.mch`: no measured value exists.
- A line for each operation: one line per machine, with the operation
  names, keeps the not-judged text short.

**Cost to change later.** Small: the line is built in one function
(`fixture_struck::housing_not_judged`) and the NC note in one place in
`nc_sim::simulate_nc`. A distance test can replace the "has workholding"
condition once a housing size is known by other means.
