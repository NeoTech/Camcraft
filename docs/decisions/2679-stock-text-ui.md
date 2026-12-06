## #2679 - Place typed text from the Stock page

Put the text form in the Stock page's Profiles group. Use the existing
single-line font and `InsertText` command from #2819. Let the viewport pick
set the start of the baseline in the stock top's X and Y coordinates. The
same fields accept typed coordinates. Engrave uses the saved profile as its
source and keeps the existing tool, depth, verification and post controls.

This keeps text placement with the other profiles and lets the operator
adjust the operation without changing the text geometry. An operation-owned
text form would need another way to store and regenerate that geometry.
Placement on a different face would require extending the command and the
stored profile frame.
