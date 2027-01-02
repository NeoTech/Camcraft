## #8410 - A frame that is not drawn says so

**Decided** (order of sarge-coordinator). `frame_skips.rs` logs each surface
state that stops a frame, with its reason, at once for a new reason and then at
most each 10 seconds with a count. A timeout, a validation error or a lost
surface also writes a status line for the user, again each 3 seconds while such
frames come, so that it does not go away while the fault lasts.

**Not decided here.** No draw is repaired. The report of #8410 shows the user
interface with no model, thus its fault can be inside a frame that is drawn,
where this log says nothing. The issue stays open.

**Dropped.** A test draw at the start: it must neither fail the start nor slow
it, and a pipeline build there can do both on the card in question.

**Cost to change later.** Small: one module.
