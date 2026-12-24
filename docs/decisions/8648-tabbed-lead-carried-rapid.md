## #8648 - Lift traverse over carried stock after a dropped tabbed lead

**What was decided:** Updated `tab_leads::CutLeads::leads` to return `(KeepCut, dropped_in, dropped_out)` when #8369 clears a lead-in or lead-out on a tabbed level, and lifted the following traverse plane across both emitters (`contour.rs` and `contour_avoid_emit.rs` / `contour_avoid_piece.rs`) via shared helpers `tab_leads::carried_safe_z` and `tab_leads::carried_link_hop`.
- `Step::carried_lift` ensures `engage_level` takes `tz.max(safe_carried)` without lowering `Link::Clearance`, `Link::Auto`, or `Link::KeepDown` down to `retract_z` / `safe_carried` (unlike `Step::traverse`).
- Both `wall_arc_top` / `wall_arc_to` / `wall_arc_hop` and `ring_entry` / `ring_link` / `ring_dive` receive `link_hop_z`.
- Tabbed window-to-window hops (`tab_ride` / `tab_window_dive`) also lift to `link_hop_z.max(safe_carried)` because `ride_leads` drops leads between windows before `CutLeads::leads`; in `contour_avoid_emit.rs`, `drop_hi` includes `safe_carried` when `prev_dropped_out || tabbed` so `ko_entry` covers the lifted band.
- Added scoped `#3704` stamp salt `stamp_8648` for tabbed `OpParams::Contour` (`tab_count > 0`) so saved pre-fix caches read `Stale` once.

**Why:** After #8409 dropped tabbed levels' lead-outs (and lead-ins), the tool no longer plowed a corridor away from the ring; the subsequent retract-plane traverse ran diagonally through uncut carried stock (e.g. 5.806 mm deep on the stadium slot repro, and on `contour_avoid` window hops and multi-ring `Arc` transitions).

**Considered and dropped:**
- Raising all retract traverses whenever `material_top > retract_z`: unnecessary for already-swept corridors and would alter unrelated paths/goldens.
- Matching the dropped-lead note string: returning booleans directly from `CutLeads::leads` is exact and unaffected by wording changes.
- Overriding `Step::traverse` on non-ring-to-ring level links: lowered `Link::Clearance`, `Link::Auto`, and `Link::KeepDown` from `clearance_z` to `retract_z`/`safe_carried`.
- Bumping `GENERATOR_OUTPUT_VERSION`: scoped salt `stamp_8648` (`tab_count > 0`) stales only tabbed 2D Contours and avoids churning unrelated operations.

**Cost to change:** Low; `CutLeads::leads` has only two callers (`contour.rs` and `contour_avoid_emit.rs`), and `stamp_8648` mirrors `stamp_8369` on one line of `stamp_modules.rs` and `stamp.rs`. When `safe_carried <= hop_z`, output is byte-identical.
