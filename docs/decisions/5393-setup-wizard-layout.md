## #5393 - Setup guide: one window size, post on the machine page, skip box

**Decided.** (1) The body of each page has one fixed height (300 px, less in a small window) and the error and "not yet" rows have a reserved height, so Back, Next, Finish and Cancel stay at one place. (2) The machine page has a "Post processor" combo. Its default is the post that the machine file names, if that post is a registry post that serves the machine and differs from the document's post. Else it follows the document. A pick is the new setup's own post. (3) The box "Set stock and WCS now" (default on) is on the machine page. Off removes the Stock and Work origin pages; a block or origin that was typed before is not applied.

**Why.** The issue asks for exactly these. The own post goes into the one batch command of the guide, so Finish stays one undo step.

**Dropped.** A free post file picker (the setup page has it). A moving window that fits each page.

**Cost to change.** Small: one draft field and one UI row.

Chosen: `SetupGuideDraft::prepare` refuses by name a post that is not in the registry (existing `post::validate`) or that does not serve the setup's machine (`posting::post_serves`, the rule of the picker). The machine is the draft's own choice, else the document's. Why: the UI list alone is not a gate (Prime Directive: validate early). Dropped: a second copy of the serving rule in the UI.
