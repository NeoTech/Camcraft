## #8648 - Lift traverse over carried stock after a dropped tabbed lead

**What was decided:** Updated `tab_leads::CutLeads::leads` to return `(KeepCut, dropped_in, dropped_out)` when #8369 clears a lead-in or lead-out on a tabbed level. Tracked `prev_dropped_out` across the level/ring loop in `crates/motion/src/machining2d/contour.rs` and raised the following traverse plane (`link_hop_z` / `Step::traverse`) to `hop_z.max((p.entry_top() + ap.plunge_height).min(p.clearance_z))`.

**Why:** After #8409 dropped tabbed levels' lead-outs (and lead-ins), the tool no longer plowed a corridor away from the ring; the subsequent retract-plane traverse ran diagonally through uncut carried stock (e.g. 5.806 mm deep on the stadium slot repro).

**Considered and dropped:**
- Raising all retract traverses whenever `material_top > retract_z`: unnecessary for already-swept corridors and would alter unrelated paths/goldens.
- Matching the dropped-lead note string: returning booleans directly from `CutLeads::leads` is exact and unaffected by wording changes.

**Cost to change:** Low; `CutLeads::leads` has only two callers (`contour.rs` and `contour_avoid_emit.rs`). When `safe_carried <= hop_z`, output is byte-identical.
