## #3479 - Review and wave guidance

The reviewer reports both priority labels to the maintainer and reads the PR
by the lower number until the maintainer decides. The optional heavy-wave
record names the PR heads and the `main` base used for its trial tree. A
clean trial merge does not establish coverage of the combined tree after
`main` moves. The post-merge batch gate checks `main`, and the cut tier
checks the tagged tree.

The older request to copy "or no priority label" into the reviewer and gate
guidance is retired. Issue #3556 replaced the owed-heavy rule in full. An
optional wave result is not a merge condition. Full heavy lanes run at the
cut. The existing targeted heavy step for a `P1` PR under the safety floor
still applies.

Changing these rules later requires edits to the reviewer and merge-ready
guidance.
