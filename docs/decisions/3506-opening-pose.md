## #3506 - Assert the opening multi-axis pose directly

We decided to assert the first stated pose in each multi-axis test directly.
The move must be a rapid at the configured clearance height with the upright
axis. The existing inherited-pose walk remains in each test.

This choice closes the review gap from #3505. The previous tests seeded their
memory with the upright pose but did not prove which move first stated it.
The direct assertion checks the one permitted opening exception without
weakening the later rapid inheritance checks.

We considered changing motion or post code and dropped it because #3300 and
#3421 already define and implement the opening pose law. We also considered
adding a shared helper and dropped it because the three suites use different
fixtures and the local assertions are clearer.

Changing this later requires updating the three named test contracts and the
review decision that the opening pose is a clearance rapid.
