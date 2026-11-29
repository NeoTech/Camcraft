## #4516 - PathPilot G64 tolerance units

- **Chosen:** Write PathPilot `G64 P` in inches in both program unit modes.
  Keep the existing `G20` header and smoothing format. Use that format
  under `G21` too, with the same nonzero floor (`P0.0001`) for smoothing.
  The mill and lathe headers use `P0.001`. The mill uses it again at the
  section reset. Neither post writes a `Q` word for `G64`.
- **Why:** Tormach's [G64/M59 Guide](https://knowledgebase.tormach.com/1100mx/g64-m59-guide)
  explicitly specifies inches under `G21` and states that G64 applies to
  all PathPilot machines. The `G64` row in the
  [PathPilot Post Processor Guidelines](https://knowledgebase.tormach.com/8l/pathpilot-post-processor-guidelines)
  independently specifies inches and includes mills and lathes.
  The [1100MX Operator's Manual](https://tormach.com/docs/download/assetlink/asset_id/539)
  (UM10586 0626A, p. 221) and the
  [PathPilot User Guide for Lathes](https://tormach.com/docs/download/assetlink/asset_id/637)
  (UM10751 1223A, pp. 163–164) list `G64 P` and `Q` without specifying
  their units. Their general descriptions do not override the explicit
  rule for post processors.
- **Dropped:** Using the active program unit for `G64` would make a
  nominal 0.025 mm header tolerance 0.635 mm under `G21`. Keep the
  existing mode for coordinates and feeds and keep the explicit `P`.
  Do not change the generic LinuxCNC post or the PathPilot plasma post.
- **Verification:** The published rule establishes how to post the word.
  A PathPilot Hub mill run under `G21` has not verified this change.
  Prior project Hub runs used the 770MX simulator (#796), but they did not
  measure G64 tolerances. A successful load or backplot does not establish
  the planner's tolerance units.
  If a controller version is found to differ, a version-specific decision
  and new mill and lathe goldens are necessary.
