## #9155 - Pins and two fixes for the queued MCP client

**Decided:** the new tests live in `listen_queue_tests.rs`, a child module of
`listen_tests.rs`. `drain_buf` walks the buffer by offset and removes the used
bytes once. A queued client that the probe drops is logged at `info`.

**Why:** the tests would take `listen_tests.rs` past 400 lines. The old loop
copied the remainder for each line. `info` matches the "client left" line.

**Dropped:** a timing test for `drain_buf` (timing assertions are not used); a
global log subscriber in the log test (it would change state for the whole
test binary).

**Cost to change later:** small; no file format or wire change.
