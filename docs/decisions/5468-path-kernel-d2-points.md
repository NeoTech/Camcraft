## #5468 - Path kernel rule states the two missing points of decision D2

**What was decided.** The rule **Path kernel on main** states two points of
decision D2 of #4882. The switch is a runtime setting, not a build option.
An unknown setting name gives a warning, and the old planner runs.

**Why.** PR #5411 added the rule and left these two points out. The
maintainer merged that PR as it is and the main session filed #5468 for the
follow-up. The source text is decision D2 in `RECOMMENDED.md` under
`## #4882`.

**Dropped.** A change to the sentence that a named operation the kernel
cannot plan is refused by name. That sentence is a different point of D2.
It stays.

**Cost to change.** One paragraph in `docs/process/issues.md`, and the pin
`path_kernel_on_main_states_the_d2_switch_points`.
