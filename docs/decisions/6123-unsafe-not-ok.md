## #6123 - a current path that its own checks refuse reports "unsafe", never "ok"

**Decided.** The status word of an operation row in MCP (`generate`,
`verify`, `get_job`) and in the job scripts is `"unsafe"` when the path is
current (`OpStatus::Ok`), the operation is in the program (not suppressed),
and one of its own live warnings blocks the post (`Warning::blocks_post`:
a gouge, a fixture hit, a rapid into the part, an envelope breach). Each row
also carries `warning_count` and `blocking` (in `get_job`: `warnings` and
`blocking`), so the `generate` reply shows the count. The words live in
`crates/app/src/script/op_status.rs`; `cam.d.ts` lists `"unsafe"`.

**Why.** The Prime Directive: a result that a check finds unsafe must never
read as ok. The post and `verify`'s top-level `ok` already refused these
paths (`held_by`), but the per-operation status said "ok", and the
`generate` reply had no count. The Issues card of the app already shows
such an operation as "the post refuses it" (`Word::PostRefused`), so the UI
needs no change.

**Dropped.**
- A fifth `OpStatus` variant, or a read of the warnings in `status_of`:
  `status_of` is the freshness law that the post, `generate`'s skip of
  current ops and the stamp use. An unsafe path is still current; a
  regenerate with the same inputs lays the same moves. Mixing the verdict
  into freshness would make a no-name `generate` loop on it.
- `"failed"` or `"incomplete"`: both say that generation did not finish,
  which is untrue here and would hide the path that the user must inspect.
- `needs_review` alone does not make a row "unsafe": a review flag is not a
  finding of an unsafe move.
- Keeping the rough above the jaws by itself (the issue's second
  expectation) is fixture avoidance in the generator: #5442 (effort:max).
  The default bottom (`BottomOfModel`) stays; the "unsafe" word and the
  post refusal name the result instead.

**Cost to change.** One function. The generated moves do not change, so
`GENERATOR_OUTPUT_VERSION` is not bumped.
