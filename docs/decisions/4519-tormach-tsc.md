## #4519 - Tormach 1500MX through-spindle coolant; M59 profiles not written

- **Chosen (TSC):** `assets/machines/tormach-1500mx.mch` states
  `Through-spindle` with `M207`. The Tormach mill post writes `M210`, then
  `M9`, at the end of a section that started `M207`. Explain says the two
  words (`THROUGH-SPINDLE COOLANT ON` / `OFF`, our own text).
- **Why:** Issue #4519 cites the PathPilot web page "Supported M-Codes
  Reference", page 1: `M207` starts through-spindle coolant on the 1500MX,
  and `M210` stops it. No Tormach page says that `M9` stops it. `M210`
  is the stop that the page states. `M9` stays after it: it was there
  before, and it stops flood and mist in each case.
- **Keyed on the word, not on the name:** only a section that wrote `M207`
  gets `M210`. A shop that states its own through-spindle word in a machine
  file keeps `M9` only, as before. The post does not guess a stop word.
- **Dropped (TSC):**
  - `M209` (all auxiliary coolant off) in place of `M210`. It stops more
    than the section started.
  - `M210` without `M9`. It removes a word that each coolant section had.
  - An `offCode` field in the machine file. It is a format change for one
    control word that the control fixes, not the machine.
  - `Through-spindle` in the other Tormach machine files. The issue names
    the 1500MX only.
- **Not chosen now (M59 profiles and `G64 R`):** this PR writes no `M59`
  word and no `G64 R` word. `SmoothingMode` stays unused in `tormach.cps`.
- **Why not:** the profile numbers of `M59 L` and the meaning of `G64 R`
  are in Tormach's "G64/M59 Guide". The issue gives no number, and no file
  in the repository has one. The worker session could not read the guide:
  its network access was refused. A guessed profile number is wrong G-code
  on a machine. An older PathPilot version can also stop on an unknown
  `M59`, so the words need a rule for the controller version. That rule
  needs the guide too.
- **Open on #4519:** the PR uses `Refs #4519`, so the issue stays open for
  the `M59` part. The next worker needs the guide's profile table (number,
  purpose, the 4th-axis finish profile) and the `G64 R` unit.
- **Verification:** the unit tests and one golden pin the words and their
  order. No PathPilot Hub run and no 1500MX run checked `M207` / `M210`.
  The worker did not read the "Supported M-Codes Reference" page again. The
  two codes come from the issue's audit (#4130, second round).
- **Cost to change:** one line in the machine file, one line in
  `endPreamble`, and one golden (`nc/tormach/tsc_1500mx_face.nc`).
