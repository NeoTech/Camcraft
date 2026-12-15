## #3370 - Verify: the gouge and collision laws read the tool meridian

The solid law judged a form mill (#3369) as the flat cylinder of its
diameter and flute length, and a flat- or ball-tip taper (#3368) as the
sharp cone of its angle. The first over-reports; the second sits inside
the real tip and can miss a gouge near it. No operation reaches either
tool yet (the operation doors refuse both), so no posted program was
judged wrongly. This change makes the verifier ready for #3375.

**What was decided**

- **An outline on the cutter.** `Cutter` gets `outline: Option<Outline>`.
  `Cutter::of` sets it for a form mill and for a flat- or ball-tip taper
  whose `Tool::meridian()` is sound. Every other tool keeps `None` and its
  kind's atoms, so the old kinds keep identical verdicts.
- **Copy, by a fixed array.** `Outline` holds the meridian points and the
  cutting flags in arrays of `spun::MAX_POINTS` (64), the most points a
  drawn outline may carry. `Cutter` stays `Copy`, so none of its many
  callers changes.
- **Outer split, sag 0.001 mm.** `Cutter::atoms` builds the outline's atoms
  with the tools crate's convex split (#3367) at `Bound::Outer`: a line is
  a frustum, a convex arc a torus zone, a concave arc chord frusta that hold
  the arc. The judged cutter stands at most 0.001 mm outside the real one,
  ten times under the usual gouge allowance. It can only over-report.
- **One new atom kind.** `Prof::Frus { r0, k }` is the meridian's frustum
  (rho = r0 + k s). The torus zone is the existing `Prof::Zone` (#4004).
  `Cone` and `Dove` stay for the old kinds; folding them into `Frus` would
  change old code paths for no gain in this issue.
- **The pilot is steel that does not cut.** `Cutter::pilot_top` is the top
  of the leading non-cutting segments. The solid law puts atoms under it
  with the shank and holder bands, so a pilot on the part reports
  `ShankHit { part: true }`, which holds the post, and never `Gouge`. Every
  other law reads the pilot as tool steel, as before.
- **The wall law.** The section law reads the walls above `tip_height`,
  where the cutter stands at its full radius; the band below is the solid
  law's. For an outline, `tip_height` and `lift_at` find the lowest height
  where the atoms reach the radius. A form mill's outline does not narrow
  upward (#3369 refuses an undercut), so its widest radius, the tool's
  radius, is its largest cutting radius, and the wall law reads it.
- **`Cutter::judged`** keeps an outline only while its widest radius and
  its top agree with the `ToolGeom` within 1e-6 mm. Otherwise the square
  stack stands in, as for a corner or a point that disagrees.

**Considered and dropped**

- Make `Cutter` hold `Arc<[Atom]>` and drop `Copy`. It allows any number of
  atoms, but it changes every caller that copies a cutter, across four
  crates and many files over 400 lines.
- A new `Warning::PilotHit` variant. A clearer message, but each match on
  `Warning` in the app and the UI must change (14 files). The existing
  shank text names "shank/holder"; a later change can name the pilot.
- Use the per-depth radius of `section/radius.rs` for an outline. That
  reading is for a cone on a rim boundary path; for the outline, the
  nominal radius is already the largest cutting radius, and a wrong pick
  there would under-report.

**Cost to change later**

A new warning variant for the pilot is a small, separate change. `Outline`
grows `Cutter` by about 1.6 kB; if that cost shows in a profile, the
`Arc` form can replace it behind the same methods.
