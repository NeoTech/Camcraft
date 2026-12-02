## #3909 - v0.27 guide batch 4: approach, verify findings, feed words and ring sets

**What was decided.** This batch documents the next eight unticked items
of #3909: #3765, #3766, #3770, #3775, #3777, #3780, #3787 and #3790.
Seven items get guide text. Each has a pin in
`site/tests/test_release_027_batch4.py`.

- #3765: the 2D Offset section explains **Approach distance**. It names
  2D Pocket and 2D Adaptive, the MCP key and the refusal text.
- #3770: the Plasma Profile section names the two finding kinds.
- #3775 and #3787: the controller details of the Posting page explain the
  G84 tap feed and the point on Fanuc-family feed words.
- #3777: Troubleshooting has an entry for the part rapid message.
- #3780: the 3D Finish section explains the checked link between rings.
- #3790: the 2D Offset section explains the one ring set round a part.

#3766 needs no new text. That PR was a guide correction: the V-Carve
table already gives Stepdown 5, and `test_vcarve_stepdown_default_is_five`
pins it.

**Why.** Each fact comes from the merged PR and was checked against the
source on `upstream/main` `cdad291a3`: the UI label and hover text, the
refusal constant, the `Warning` display text, the MCP kinds and the post
scripts. The text states the behaviour that `main` has now. v0.27.0 and
v0.28.0 shipped before this batch, so a text of the v0.27.0 state would
be wrong for the reader.

**Considered and dropped.**

- Removal of the "Known issue in 0.26.0" note of 2D Offset. The note
  names #3744 to #3748. This batch covers only #3744 (PR #3790). The
  batch that documents #3818 and #3823 can remove the note.
- A new page for the lead-in settings. The three pocket-family sections
  share the row, and 2D Offset is where **Pass starts at** is explained.
- A pin for #3766. A test that is green before the change is not a pin.
- An edit of the #3909 checklist before the merge. A box is ticked when
  its text is on `main`, not when a draft PR has it.

**Cost to change later.** Low. The text is prose in five guide pages. A
change of a label, a kind name or a message needs the same change in the
page and in the batch test.
