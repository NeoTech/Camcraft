## #8410 - A frame that is not drawn says so

**Decided** (order of sarge-coordinator). `frame_skips.rs` logs each surface
state that stops a frame, with its reason, at once for a new reason and then at
most each 10 seconds with a count. A timeout, a validation error or a lost
surface also shows a toast of its own, written again each 3 seconds while such
frames come. It does not use the status line: one failed frame would take a
standing warning off the screen (decision 8304684962).

**Not decided here.** No draw is repaired. The report of #8410 shows the user
interface with no model, thus its fault can be inside a frame that is drawn,
where this log says nothing. The issue stays open.

**Dropped.** A test draw at the start: it must neither fail the start nor slow
it, and a pipeline build there can do both on the card in question.

**Cost to change later.** Small: one module.
