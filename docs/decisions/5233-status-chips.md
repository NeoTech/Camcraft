## #5233 - Status strip: chips at the right, 24 px, panel ground

**Context.** UI revD slice 13 puts three chips (units, work offset, post)
at the right of the status strip. The revD mockup (29 Nov, image 3) shows
a strip of 24 px on the panel ground, darker than the canvas. Before this
change the strip was 22 px tall on the lighter header ground
(`strip_fill`), and a theme could raise it through `control_height`.

**Chosen.** The built-in `status_h` is 24. The strip paints the panel
ground (`ink`) with a hairline at its top edge. The chips are small
outlined labels, not boxes of the control height, so they fit in 24 px.
No count is shown (decision of 2026-11-28). The work-offset chip shows
`setup::wcs_name`, the word the setup tree shows and the post uses (for
example `preset 1` on the Heidenhain post), never a fixed G-word.

**Dropped.** A new theme key for the strip ground (the theme file has no
key for it; the panel ground is already the window ground). Plain text
without an outline for the chips (the roadmap says "chips").
