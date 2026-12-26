## #9222 - The host decides how many builds run

**Decided.** A build needs no build slot of the broker. On a host where each
build goes through one shared build queue (`buildq`, or a program that does
the same), the queue decides. A host without one keeps the limit on local
builds of the setup record, and 1 without a record. The build slot of `coor`
stays as a voluntary feature. The section "Tools of a build host" in
`docs/process/roles.md` is the one list of the tools, their addresses and who
installs them. The maintainer ordered the change on 2026-12-26.

**Why.** The broker calculates its number of slots from the load of a host. It
does not see the memory, the disk pressure or the size of a build, and it is
one design for all hosts. The host has these data at the time of the build.
The queue is there to wait in. Thus a full queue refuses no work until more
than two builds wait, and the load does not set the level of a host with a
queue: the queue itself holds the builds back.
A list of the tools in one place lets each agent find and install them.

**Considered and dropped.**

- Keep the limit of the broker. It stops builds on a host that has room, and
  it permits builds on a host that has no memory left.
- Remove the build slots from `coor`. They still show who builds where, and
  they find a host with room.
- One build at one time on each host without `buildq`. It would slow hosts
  that have no queue yet.

**Cost to change later.** Low: text only. The rule is in one place (**The host
decides its builds**), and the skills cite it.
