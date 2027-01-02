## #7550 - A project opens at the row and the view of its save (flow slice 30b)

**What was decided.** Save keeps the selected row and the orbit of the
view for that project path in `places.json` beside the user's
preferences (the newest 20 projects). Open goes there when the place
still fits the document; else the project opens as before.

**Why.** It is view state of one user: in the project file it would
travel with a shared job, and a look would make the document unsaved or
change its file on each save of a view.

**Dropped.** A key in the project file (format change, a shared view);
keeping the place at every selection (a write per click).

**Cost to change later.** Small: `state_reopen_place.rs`.

**Repairs after the first read (#9515).** A broken `places.json` is not written over, as the panel setups file is not: one log line, no place is used, the file waits for a repair. Taking the file aside and starting a new one was dropped: it would hide the break. The Post and Machine nodes open windows, so the kept page is Settings, Fixtures or Tools. A place is used whole or not at all (row and view together). One camera limit of 100,000 mm holds for zoom, framing, a kept view and the standard views.
