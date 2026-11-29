## #1119 - the tool shape window names its fields

**Decided.** Each field of the tool shape window (Draw cutter, the tool
body with its lathe placement and assembly, the holder picker) takes its
row label as its accessible name. A label followed by one control in a
wider row goes through the new seam helper `layout::labelled`. Where one
label stands before several fields, each field takes the label plus its
part: "Tip X", "Tip Y", "Tip Z", and "Insert radial toward" / "away".

**Why.** A local census over all `camcraft-ui` lib tests (a patched
egui_kittest, not committed) found 158 unnamed widget entries in this
window, the largest group after the optional-group switches (#4524).
egui_kittest 0.37 fails a test on each one (#658).

**Dropped.**
- One name for the three tip fields ("Tip (mm)"): a screen reader then
  says the same name three times.
- The tool library list (Holder column, CSW fields): PR #4481 changes
  those files now. That group waits for #4481.

**Cost to change.** Low: names only, nothing visible.
