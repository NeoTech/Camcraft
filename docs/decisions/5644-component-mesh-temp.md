## #5644 - Give each component mesh fixture its own temporary path

**Decided:** Add a process-local atomic counter to the temporary file name in
`tool_library_holders/component_mesh.rs`. Keep the process ID and the
`<tag>.<extension>` suffix. Each helper call receives a different counter value.
The change affects test fixtures only. It adds no dependency and changes no
production behavior.

**Why:** Two parallel tests call `wide_holder` in the same process. A name
that contains only the process ID and tag lets both tests write one file.
One test can then read incomplete contents while the other test writes.
The counter separates these writes and keeps the existing source-name checks.

**Considered and dropped:** Different caller tags would separate the two known
callers, but later calls with the same tag could share a path again. A private
directory for each call would also isolate the files, but needs directory
allocation and cleanup beyond this small fixture change. Serial test execution
would hide the shared path and reduce parallel execution.

**Cost to change later:** A different temporary-file allocator would change this
helper and its path-isolation test. Keep the suffix checks and the two independent
file contents. No project format, application command, or production API changes.
