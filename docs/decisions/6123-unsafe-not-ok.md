## #6123 - a current path that the post refuses never reports "ok"

**Decided.** One predicate, `operation::post_hold`
(`crates/app/src/operation/post_hold.rs`), says whether an operation holds
the post with its own findings. It holds when the operation is in the
program (not suppressed) and either one of its live warnings blocks the
post (`Warning::blocks_post`: a gouge, a fixture hit, a rapid into the
part, an envelope breach) or it carries `needs_review` notes. Every
surface reads it:
- The status word of an operation row in MCP (`generate`, `verify`,
  `get_job`, `set_operation_do_not_touch`, `set_operation_setup`) and in
  the job scripts. A current path that the post refuses reads `"unsafe"`
  (a blocking warning) or `"needs_review"` (review notes only), never
  `"ok"`. Each row also has `warning_count` and `blocking` (`get_job`:
  `warnings` and `blocking`).
- `verify`'s `held_by`.
- The app: the operation state (band, pill, Browser row, Issues card) and
  the Status column of the post dialog. The post dialog said "Ready" for
  such an operation and now says "Post refused". The app counts the same
  live warnings as MCP (the cached ones plus the first-traverse recheck),
  not only the cached ones.

`cam.d.ts` and `docs/agents/mcp-tools.md` list the new words.

**Why.** The Prime Directive: a result that a check finds unsafe must never
read as ok. The post and `verify`'s top-level `ok` already refused these
paths (`held_by`). But the status of each operation said "ok", the post
dialog said "Ready", and the `generate` reply had no count.

**Dropped.**
- A fifth `OpStatus` variant, or a read of the warnings in `status_of`.
  `status_of` is the freshness law: the post, `generate`'s skip of current
  ops and the stamp use it. An unsafe path is still current, and a
  regenerate with the same inputs lays the same moves. If the verdict were
  part of freshness, a `generate` call with no name would loop on it.
- `"failed"` or `"incomplete"`. Both say that generation did not finish.
  That is untrue here, and it would hide the path that the user must
  inspect.
- Routing `posting.rs` through `post_hold`. The post's own law
  (`stream_records`, `review_problems`) writes the program and is under the
  safety floor. It applies the same three conditions; this PR leaves its
  code as it is.
- A rough that keeps itself above the jaws (the issue's second
  expectation). That is fixture avoidance in the generator: #5442
  (effort:max). The default bottom (`BottomOfModel`) stays; the status word
  and the post refusal name the result instead.

**Cost to change.** One function. The generated moves do not change, so
`GENERATOR_OUTPUT_VERSION` is not bumped. The app's rows now run the live
first-traverse recheck, as MCP's `get_job` already did. The PR body
records a timing.
