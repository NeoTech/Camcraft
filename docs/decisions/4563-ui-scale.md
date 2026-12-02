## #4563 - UI scale setting

**Decided.** The app has a "UI scale" setting in Settings > Appearance.
The steps are 75, 100, 125, 150, 175, 200 and 250 %. The default is 100 %.
Ctrl+Plus (or Ctrl+=) and Ctrl+Minus step it, and Ctrl+0 resets it to 100 %.
The value goes to the per-user `view.json` (key `ui_scale`, a word such as
`"150 %"`). It is view state, not a command, and undo does not change it,
the same as the line width (#2958).

The shell gives the value to egui as its zoom factor
(`Context::set_zoom_factor`). The native shell draws with the window scale
times the zoom (`view_pass::shell_scale`) for the 3D target size and the
line width. The egui `ScreenDescriptor` uses `full_output.pixels_per_point`,
the value that egui tessellated with. The browser shell already reads
`ctx.pixels_per_point()`, which includes the zoom.

**Why.** A display that reports a scale of 1.0 on a high-DPI screen draws
the UI too small. The zoom factor scales text, icons and spacing together.
Theme font sizes change only text. Fixed steps keep the value easy to read
in the file and in the combo box, and an unknown word reads as 100 %.

egui's own keyboard zoom is turned off. It changes the zoom in steps of its
own, outside the setting, and the next frame puts the setting back. Our key
handler steps the setting and keeps it.

**Dropped.**
- A free percentage (a slider or a number field). The fixed steps are
  enough, and a value from a file needs no range check.
- A start option (`--ui-scale`) and an environment variable
  (`CAMCRAFT_UI_SCALE`). Ctrl+Plus works on the first frame, so the user can
  make the window readable without the setting. A start option can come
  later as a separate issue.
- The command table (`panes/table.rs`) for the zoom keys. The keys have no
  menu row, and a row for each step adds no value.

**Cost to change later.** Low. A new step is one enum entry. A free value
needs a new file word format with a range check.

**Review fix.** Extract cohesive modules from the five reviewed UI source
files. Each original file becomes smaller than it was before this PR.
Each extracted module stays below 400 lines. A test pins these limits.
The pane-fold fixture expects the current seed's 93 cached warnings.
Its three tests keep their exact warning-count assertion.

**Why.** The 400-line rule forbids growth of an oversized source file.
The extracts remove that growth and preserve the existing API and behavior.

**Dropped.** Split all existing declarations and dispatch code in these
files. That refactor would change much more code than the reviewed additions.
Some declarations would need API changes to fit below 400 lines.

**Cost to change later.** Low for the extracted modules. Splitting the
remaining oversized declarations needs a separate refactor with its own tests.
