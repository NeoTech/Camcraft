# #4252 - the live listener ends a session with an explicit shutdown

**Chosen:** `serve_client` now runs the session in `serve_session` and then
calls `Stream::shutdown_write` (best effort) before it drops the socket. The
client reads end of input when the session ends, also when another handle on
the same connection is still open.

**Why:** On Windows, the `mcp_live` test binary also runs `ui_link` tests, and
those tests start `camcraft-cli` child processes at the same time. A child
process can inherit the accepted socket. While the child runs, its handle keeps
the connection open after the listener drops its own handles. The client then
sees no end of input in its 3 s read window, which matches the panic at
`idle_timeout.rs:72` (`TimedOut`, os error 10060). It also explains why the
failure is intermittent: it occurs only when a child starts during the window.
A shutdown acts on the connection, not on one handle, so it does not depend on
who else holds a handle.

**Pin:** `mcp::listen::tests::an_idle_session_ends_the_connection_while_another_handle_is_open`
holds a second handle (`try_clone`) on the server end, the same state that an
inheriting child gives. It fails without the shutdown on any OS.

**Dropped:**
- A longer client read timeout in the test. It hides the defect: a real client
  of the app also waits for the close, and it can wait as long as the child runs.
- Marking the accepted socket non-inheritable with a Windows API call. It needs
  `unsafe` platform code or a new dependency, and it fixes only this one source
  of a second handle.
- `Shutdown::Both`. `Shutdown::Write` is the existing `Stream` helper and is
  sufficient to give the client end of input.
