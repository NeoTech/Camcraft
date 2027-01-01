# #8719: the card layout on every group of the operation page

**Chosen.** Each group of an operation page is drawn as one card: one narrow label column, the field
or the dropdown takes the rest, and the unit stands in the field. A titled part inside a group is one
line in sentence case that folds. A height is such a part with **From** and **Offset**, and the Z that
comes out stands in the field of the offset. The pages with tabs, the page of a tool and the page of a
model use the same card, and so does the setup page. The rows are low; **Comfortable rows** in the View menu of the window keeps
the taller ones, and the choice is stored for the user.

**Why.** The heights of a Contour stood on one row each, with a dropdown and a number: the names were
cut ("Top of mo...") and the Z had a line of its own. Capital headings with a rule read as captions.
A machinist reads down one column of labels and one of numbers.

**No word is cut.** A label that is wider than the column has a short name (below). A long name in a
dropdown shows its first whole words, and its hover and its list have all of it. Where no whole word
fits, or another name of the same list would read the same, the middle goes and both ends stay
("ROUGH_12...234"); names that differ only in the middle show that part,
and names that still read the same have their place in the list after them. One function does this for the
lists and the caption of the ribbon (`layout/short_form.rs`). Considered and dropped: whole words only,
because two tools then both read "...". A header leaves out whole parts from the right; on the Tool line T, S and F
stay. A test walks every kind of operation in the narrowest pane and fails on a cut word.

**Numbers.** A length shows three decimals, and more only where the number has more: a typed 0.0125
reads 0.0125 and not 0.013. That holds for each number of up to 15 digits. A fraction such as a third
has no last digit and reads with three. A number that is not zero never reads as zero: a very small one
reads with its power of ten ("1e-12"), and the field takes that text back. An inch field keeps its four
decimals. The stored number never changes by a look.

**An optional part** ("Tilted plane (3+2)", "Rest machining") is one row with its box in the field
column, and its rows stand under it while it is on. The heading with a triangle of its own was one
more look for the same thing.

**Short labels.** A label that is wider than its column has a short name of at most 16 characters
(`layout/short_names.rs`), so each field of a page starts at one place. The help of the row, a screen
reader, the search and a refusal keep the whole name. A wider column for one row was the first
version; it moved the fields of a page out of their line.

**A test holds the layout.** `tests/card_walk.rs` draws each kind of operation, the setup page on each
kind of machine, and the pages of a tool and a model, in two widths, both units and each language that
ships. It fails by name on a field off the edge of its page, a cut word, a unit outside its field, a
field that is not the shared one, and a label without a help text. What is wrong today stands in
`tests/card_walk_known.txt`; that list gets shorter only. On this day it has help texts only: the owner
of the UI reads the words first. One button may have a unit for its name: the one that changes the unit
of the spindle speed.

**A narrow pane.** The workspace lets a user drag a card to 160 points, docked and floating. One row that
was wider than the pane widened the whole page there, and each line after it ran past the edge. Now a row
never widens its page. Where the two columns have no room for a number with its unit (under about 260
points), a row has two lines. Considered and dropped: a larger least width for the Properties pane, because
it takes room from the view on a small screen and changes the saved layouts; a smaller label column, because
it cuts the labels.

**The ribbon keeps its places.** The Setup group shows the name of the active setup in the width of its
button, and its hover has the machine type too. With the whole caption the group grew with the second
setup, and each button right of it moved under the pointer.

**The picture of the tool** stands inside the Tool field. Beside it, it moved the field off the edge.

**Reasons in Issues.** A Pocket that is narrower than its tool and a height that does not resolve are
Issues rows from the same functions that wrote the words on the page. The page has a state word and
a mark. A reason that Issues does not name stays on the page, and
each height that does not resolve says so on its own row in the warning colour.

**Spacing.** A row and its gap take 24 points, with "Comfortable rows" 32. The words of each header
start 16 points in, and its line ends where the fields end. The owner of the UI chose this from three
versions, and the taller one for the switch.

**Drag.** Each number field that a drag changes says so: an up-down pointer, a quiet mark at its right
end and a label with the step. The mark is paint, no button: small arrows to click would stand beside
the place where a click starts typing. It gives way where the field has no room for it.

**What stands in a field never covers the number.** The Z of a height, "Auto" and the unit of a text
stand beside the number where both have room, measured from the text that is there, and under the field
where they have not. A refused text says so in a line under its row, because a row is one line high.

**What the user holds stays.** The card changes its layout while the user types, pulls or has a list open: by the
width of the pane, by a line that comes, by higher rows. A field has its identity from its place: the part of the
page, the whole name of its row, the open page (the setup, its stock, its work zero), the thing that the page edits
(the document and its operation, setup, tool or fixture), and no count of the widgets before it (`layout/row_id.rs`). In one place there is
one row of a name, and a test holds that, so a row that goes never leaves its text to its neighbour. Considered and
dropped: the count of egui, where a label on a line of its own made the field another field and the text was lost.

**A warning never waits.** When a pull makes the page refuse, the line stands over the fields at once, and
the rows under it move by a line. Considered and dropped: to hold the rows still while a mouse button is
down. That held back refusals too: after a cancelled touch, when another document came, or when the group
folded before the release. A row that moves is better than a late warning.

**One advice waits for the end of a pull.** The advice that a tool is too wide for its 2D Pocket builds the
outline of the job. On an outline of thousands of points that takes longer than a frame. An answer that took
8 ms or less stays live. A longer one waits while a number is pulled, and only then: the page shows the last
warning, or one line that says so. The release, Esc, a lost pointer, a lost window and another page end the
wait in the same frame. A typed number never waits. Generate and the post judge for themselves at each time.
Considered and dropped: to keep the outline and to compare only the number with it. With a boundary the
outline itself follows the stock to leave, so that would be a second copy of the rules of Generate.

**Dropped.** A fixed label column that cuts a long label; a line under each field for the Z; the kit's
`section` for the parts of a group, because it writes its title in capitals.

**Cost to change later.** The rules are in `layout/card.rs`, `card_parts.rs` and `card_facts.rs`. The
pages only name their rows.
