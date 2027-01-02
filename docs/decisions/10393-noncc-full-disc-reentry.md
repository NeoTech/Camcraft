## #10393 - 3D Pocket: non-centre-cutting pass restart requires full disc clear

**What was decided.**
1. In `crates/motion/src/machining3d/reentry.rs` (`reenter`), a tool that is
   not centre-cutting now requires the **full tool disc** to be proved clear
   (`plunge_law::disc_cleared`) before plunging at a pass start inside a level.
   The #3885 exception that allowed plunging when only the inner core (half the
   tool radius) was clear — posting a path note (`CORE_DIVE`) while the outer
   rim plunged up to 2.37–3.8 mm into stock — is removed.
   Where the full disc is not proved clear (and no open-side entry applies),
   CamCraft tries a clean helix or zig-zag ramp along the first cut. If
   neither fits cleanly, the operation is refused by name
   (`approach::CENTER_CUT_REFUSAL`) naming a centre-cutting tool (and turning
   Offset shells off where applicable) as the way out.
2. In `crates/motion/src/machining3d/held_refusal.rs`, the two gaps moved from
   #10221 are closed together:
   - Compare actual plunges taking stock (XY position within 0.001 mm, end Z
     and depth within 0.001 mm, full disc not cleared by earlier cuts of the
     same path below `material_top`) between the current run and the
     steep-chord baseline run, rather than comparing only the `CORE_DIVE` note.
     A harmless note on the baseline run no longer lets a new deep plunge pass.
   - Remove `!shell` from `asked` so Offset shells are checked too, and name
     `"turn Offset shells off"` in the refusal text when Offset shells are on.

**Why.** Option 2 from #10393 needs zero unsupported handbook depth limit and
is strictly safer: a non-centre-cutting end mill is not permitted to plunge
its outer rim into uncut stock at a pass restart. On the `HELD` regression job
from #10221, `main` plunged 2.369 mm into stock with `Entry3D::Helix`
(radius 3.248 mm) and with `Entry3D::Ramp` (10 deg), both with and without rest
passes.

**What was considered and dropped.**
- Allowing a rim plunge up to a fixed depth limit (option 1 of #10393): no
  verified tool-maker or handbook source justifies a universal rim-plunge depth
  limit across arbitrary tools and materials.
- Keeping the #3885 core-only plunge for `NAMED` (0.92 mm rim plunge): that
  job still plunges 0.92 mm of uncut stock with a non-centre-cutting tool. It
  is now refused by name (`held_core_dive::a_plunge_that_was_posted_before_is_now_refused`).
- Comparing only the `CORE_DIVE` note in `held_refusal.rs`: a harmless note on
  the baseline run allowed a new deep plunge to pass.

**Consequence.** Some non-centre-cutting 3D Pocket jobs that previously posted
with a `CORE_DIVE` note (including `NAMED` with a 0.92 mm rim plunge) are now
refused by name. Switching to a centre-cutting tool clears the refusal.

**What was not exercised.** The full 12 Offset-shell random jobs sweep from
#10393 comment 8267832050 and the full `cargo xtask gate` suite.

**Cost to change later.** Small: `reentry::reenter` holds the full-disc gate
and `held_refusal::held` holds the baseline comparison.
