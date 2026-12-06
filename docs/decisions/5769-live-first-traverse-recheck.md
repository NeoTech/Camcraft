## #5769 - Recheck first XY traverse clearance against live workholding at post time

**What was decided:** Leave `GenStamp` free of workholding so moving, adding, or removing tagged fixtures keeps `OpStatus::Ok`. Add `first_traverse::effective_warnings` / `entity_warnings` to replace cached `Warning::FirstTraverseLow { fixture: true, .. }` (and any superseded cached first-traverse height) with live first-traverse verdicts across upright, 3+2 tilted, rotary swept, and posed laws. Call it from `posting::op_streams_by` (covering every post path), `script::api::{holds_post, op_view}`, and `mcp::job::verify`.

**Why:** Keeping live first-traverse rechecking in the per-op post warning stream and verification views (rather than `verification_gate`) preserves `OpStatus::Ok` on fixture edits, blocks posting and `verify` whenever a live fixture exceeds the first-traverse plane even off the swept path, unblocks posting when a fixture moves clear in Z without regenerating, exposes any masked stock-top violation, and leaves `verification_gate`'s swept-toolpath contract intact.

**What was considered and dropped:** Including fixture hashes in `GenStamp` (forces regeneration on workholding edits), mutating cached `toolpath.warnings` inside fixture commands (drops generation diagnostics if the fixture moves back), and injecting first-traverse warnings into `verification_gate` (breaks tests that assert swept-only `verification_gate` results).

**Cost to change later:** Low; contained to `crates/app/src/operation/first_traverse.rs`, `posting.rs`, `script/api.rs`, and `mcp/job.rs`.
