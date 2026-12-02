## #4457 - Group the holder form rail by spindle taper

**Decided:** Use the taper order from the Holders page, including the mounted
machine's taper first. Within each group, put document holders before built-in
holders. Put any taper that exists only in the document after the catalog
groups. Use the existing document editor and the built-in read-only view for
navigation. Group document holders by their applied taper so a draft edit does
not move the open row.

**Why:** The same taper order helps users find a holder from either screen. A
built-in label distinguishes a catalog holder from an editable copy with the
same name. A switch checks the draft after the form stores the current frame's
edits. If it is dirty, the form keeps it and directs the user to Apply or to
the existing Cancel action, which explicitly discards the draft.

**Considered:** A switch prompt could offer to discard and continue. Keeping
the draft in place reuses the form's existing actions and avoids a second
discard path. Adding a prompt later would require storing and validating its
pending target. The tool editor grouping remains a separate change after
#4510. The holder form's named layout test remains queued for integration
when its shared test file can be updated.
