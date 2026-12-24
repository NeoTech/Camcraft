## #2587 - simview window, slice (c): the program and the findings

**Recommended default, taken unattended** (AGENTS.md "Autonomous Work
Law"). The maintainer can overturn each point below. This is the first PR
of slice (c); it has no 3D playback, so the issue stays open.

- **Placement.** A second binary, `camcraft-sim-window`, behind the
  feature `window` of `camcraft-simview`, as the slice (a) decision says.
  The default build, its dependencies, `camcraft-sim` and the release
  packages do not change. The window binary is not shipped.
- **Command line.** The arguments of `camcraft-sim check`, parsed by the
  same code. No file dialog and no reload.
- **Model and view.** `viewer` (always built, no UI) holds the lines, the
  findings, the line marks and the selection, so the normal gate tests
  them. `window` (feature) draws it. The view tests run only with
  `--features window`.
- **One read of the program.** `check::judge` reads the NC file itself.
  The window reads the text before and after the check and shows an error
  when they differ. Dropped: a `judge` that takes the text, which changes
  `check` for the window alone.
- **Lines.** A line is marked with the worst kind of the findings that
  name it (FAIL, then NOT JUDGED). A click selects the first finding of
  that kind, so the message agrees with the mark. A finding with no line,
  or a line past the end, marks and selects no line. Failures past the
  report's cap mark no line, and the window says so.
- **Exit code.** When the window closes, the program exits with the code
  of the check, with 3 when the check had not ended, and with 1 on bad
  input. A script cannot read a pass from a check that did not finish.
- **Cut text.** A row shows at most 500 characters of an NC line and 200
  of a message, the selected message 4000, each marked as cut. A frame
  then costs the same for each file size. A judge error is shown in full.
- **Colours.** Those of the active egui visuals, so the window follows the
  system's light or dark theme, except FAIL, NOT JUDGED and weak text
  (notes, line numbers, the hint). egui's stock colours read under 4.5:1
  (WCAG 2.x) on its panels: light 3.76, 2.79 and 2.89, dark 4.31 (FAIL) and
  2.70 (weak). The window has its own for each theme, and a test measures
  what it paints. Text on a selected row takes egui's ink for a selection,
  as a kind colour does not read there. No new edge between our crates: the
  `camcraft-ui-kit` theme was considered and dropped. It gives two items,
  under the five of "No new dependency between our crates", and the edge
  would change the crate reach pinned in `xtask/`, a process file. The
  maintainer can ask for it.
- **Verdict.** The check's own result line. "Named above" reads "named in
  the list" in the window; `camcraft-sim check` prints what it printed.

Provenance: our own window over our own report; egui's documented panels
and virtual scroll area.
