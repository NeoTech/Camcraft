## #8072 - the Stock to leave row of the 3D Finish page

**Decided.** The row is the 3D Pocket row (same label, same number field, mm
and inch), on the Passes tab above Cusp height, with a hint that names the
ball-nose limit. With a flat end mill or bull-nose, a draft value other than
0 is named ahead of Apply the way #6300 names each refused draft: the page
shows "Apply will be refused - see Issues", and the Issues row carries the
command's own reason. The command refuses the Apply, so nothing is stored.
The page asks about the drafted tool, and also when the draft changes only
the tool or the pattern, so a ball put on together with a stock to leave is
not named. A drafted tool of a kind 3D Finish never takes is named as that
first, as Apply names it.
One case differs (follow-up issue): a ball on Parallel changed to a flat tool,
Waterline and a stock to leave at once. The Issues row names the reason of the
drafted values; the command's banner can name the first order's reason (the
Parallel pattern).

**Why.** A reason printed under the row would be a second refusal style on
one page. #6300 puts the reason in the Issues card.

**File size.** `mill3d_page.rs` was 406 lines, so the Cusp height rows moved,
unchanged, to `finish3d_leave_row.rs` with the new row. The page is now 404.

**Not done.** The advisory of the slice plan (where the real ball fits but
the ball grown by the allowance does not) is not here. Slice 1 computes no
such figure. It needs new geometry: the reach of both radii compared over
the same ground, and a path note for the places where they differ.
