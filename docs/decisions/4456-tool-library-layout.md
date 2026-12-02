## #4456 and #4457 - Tool library layout round 2 and the grouped rail

**Decided:** One PR holds both issues. The tool editor rail has two
groups. "Document" lists the document tools and a click opens the tool in
the editor. "My library" lists the user's own solid tools from the
library file (not the built-in catalog). A click on a library tool shows
that row in the My library list, where Add to document is. A document
tool with unapplied edits keeps its draft on a switch, and the footer
refusal says to Apply or Cancel first.

**Decided:** The Recipes table draws the Vc and fz fields in a second
grid line under each row, in the Spindle rpm and Feed columns. The
Unknown row is not drawn while the stock material has its own row. The
row stays in the draft.

**Decided:** Dimension values of the side drawing are placed inside the
drawing area and below any value that they would cover. The gauge value
reads "gauge N" so that it fits the room left of the drawing.

**Why:** The groups follow the mock-up. A silent switch dropped the draft
of a tool, which the issue forbids. Placing values by their size removes
the clipped and overlapping labels at any window width.

**Considered:** Listing the built-in catalog tools under "My library".
They have the Catalog source already, and the list would be long. A
switch prompt with a discard choice. Keeping the draft and naming the
two explicit actions reuses the footer and adds no second discard path.

**Decided (help text):** The tool editor has one short help line under the
CUTTER, SHANK and assembly headings and on the Recipes tab. The headings
have a tooltip with the detail. A hint line over the rows says how many
operations use the open tool: with an unapplied edit, what Apply does
("will need regeneration"); after Apply, how many read stale. The count
reads the operations' own status (`operation::status_of`) for the
operations whose tool is the open tool, kept for one document version. No
new stale mechanism. It does not say which operations; the browser tree
and "Regenerate all stale" in the status bar do.
