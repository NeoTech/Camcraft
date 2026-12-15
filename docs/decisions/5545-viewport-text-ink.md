## #5545 - Text on the 3D view reads on the view's own ground

**What was decided.**
- The view ground follows the theme: the 3D pass clears to the table's `viewport` token, light in the light theme. So the issue's premise (a dark view under light-theme inks) holds only for the headless shell harness, whose stand-in view texture was a fixed dark colour. The harness texture now wears the live theme's `viewport` token and follows a theme switch. The light golden `egui_app_light.png` is already stale and is regenerated at the cut, so this change does not touch it.
- Text drawn on the view goes through one door, `ground_ink::text_ink` (and `hint_ink` for the corner hint): the plane labels (Clearance, Retract, Top, Bottom) and the X, Y and Z axis letters start from the ink of the line or mark they label and are kept when it reads at 4.5:1 against the ground. Otherwise the ink is blended toward the better of white and black, in 1/64 steps, until it does. The dark house inks that pass are unchanged.
- A test walks the line inks that the draw sites feed to `text_ink` (the height planes' inks and the axis sets) plus the hint, for both built-in tables, against their `viewport` token at `contrast::BODY` (4.5:1), tokens only. A second test pins that the live height planes wear inks from the walked set.

**Why.** The measured failures on the real light ground were the Clearance grey (2.2:1, a dark-ground ink on both grounds), the Top label (3.7:1), Retract (4.4:1) and the Y axis letter (3.3:1). The lines they label need only 3:1, so the line inks stay as they were; only text is lifted.

**Considered and dropped.**
- Re-tuning the line inks: it would move toolpath and overlay pixels for a text-only problem.
- Making the 3D view dark in the light theme: it contradicts the theme's `viewport` token, #698 and the existing ground-follows-theme tests.
- The Bottom hue (red vs purple) from the issue: Bottom is the cut ink, red on both grounds on current main; nothing to change.

**Cost to change.** One function; a new label ink is one entry in the test's `text_line_inks` list.
