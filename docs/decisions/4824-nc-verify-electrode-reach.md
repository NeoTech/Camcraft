## #4824 - NC verify sizes the fixture stack as the post gate does

**What was decided.** The fixture laws of the NC verify
(`nc_sim::checks::verify_sections`) read
`camcraft_tools::undercut::fixture_geom` for the tool stack. The post gate
(`fixture_struck::op_hits`) reads the same function. The solid law against
the target model keeps `Tool::geom()`.

**Why.** `Tool::geom()` gives a sinker electrode the radius X/2. The fixture
laws sweep coaxial cylinders, so each face corner was outside the swept
solid. `fixture_geom` reaches the farthest corner (#4773).

**The reach.** No user path gets to this defect today. The tool map of the
NC simulation (`nc_sim::tools::geometry_problem`) refuses each kind that is
not a milling cutter, by name, before a law runs. An electrode and an
undercut head are in that set. The test
`nc_electrode_is_refused_from_every_tool_source` pins the refusal for the
three tool sources. The change is thus a guard for the future: if a later
change maps a kind with a wider fixture stack, the fixture laws are already
correct for it. The issue asked for a lower priority in this case, so its
label changed from `P1` to `P3`.

**Considered and dropped.**

- No code change, only the priority change. The two fixture checks then
  stay different, and the first PR that maps an electrode gets the defect
  silently.
- A pin through `simulate_nc`. It cannot reach the fixture laws with an
  electrode, because the tool map refuses the kind. The pin is a unit test
  of `verify_sections`.
- An electrode in the tool map of the NC simulation. That needs a box atom
  in the stock simulation of an external program. It is new behaviour, not
  this defect.
- `fixture_geom` for the solid law too. That law judges the cutter against
  the target model, and a wider radius there reports gouges that are not
  real.

**Cost.** One line. To change it back, replace `steel` with `geom` in
`verify_sections`; the unit pin then fails.
