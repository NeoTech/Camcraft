//! What lights under the mouse is what a click takes. Every pick of
//! `pick_collectors::ALL` on its own page, and the Face, Edge and Vertex mode
//! of an operation, over a raster of places on the part: the place that lights
//! is taken by a click, and the place that stays dark changes nothing.
//! Gate map: covers ui::interact, ui::feature_click, ui::sheet_tab_pick,
//! ui::wcs_circle_pick and ui::boundary_draft.
//! Provenance: our own pick law; no vendor material.

use super::*;
use crate::interact::{pick_at, update_hover_with_mods};
use crate::pick_collectors::ALL;
use crate::state::HoverHit;

/// Places on each side of the raster.
const RASTER: usize = 9;

/// All that a click can change, without the status line and the light.
fn work(s: &State) -> String {
    let picks = (&s.axis_pick, &s.plane_pick, &s.wcs_pick, &s.points_pick, &s.cylinder_pick, &s.origin_pick, &s.locate_pick);
    let text = s.sketch_ui.text.as_ref().map(|t| (t.picking, format!("{t:?}")));
    let align = s.model_align.as_ref().map(|d| (d.picking, d.picks.clone()));
    let tilt = s.tilt_face.as_ref().map(|d| (d.picking, d.taken.clone()));
    format!(
        "{picks:?} {align:?} {tilt:?} {text:?} {:?} {:?} {:?} {:?} {:?} {:?}",
        s.wire_sync,
        s.handle_bar.measure.picks,
        s.op_ui.params,
        s.op_ui.area,
        s.boundary_pick,
        s.history.revision(),
    )
}

/// The light at `p`.
fn lit(s: &mut State, p: [f32; 2], mods: Mods) -> (Option<HoverHit>, bool) {
    s.viewport_hot = true;
    update_hover_with_mods(s, p, false, mods);
    (s.hover.clone(), s.pick_preview.mark.is_some())
}

/// The raster over the part, in the view of the frame.
fn places(s: &State) -> Vec<[f32; 2]> {
    let ([x0, y0], [x1, y1]) = s.viewport_rect;
    let at = |i: usize| 0.2 + 0.6 * i as f32 / (RASTER - 1) as f32;
    (0..RASTER * RASTER).map(|k| [x0 + (x1 - x0) * at(k % RASTER), y0 + (y1 - y0) * at(k / RASTER)]).collect()
}

/// Walk the raster: `arm` before each place, light, click, compare. Gives how
/// many places were lit and how many were dark.
fn walk_raster(h: &mut H, what: &str, mods: Mods, arm: &dyn Fn(&mut State), misses: &mut Vec<String>) -> [usize; 2] {
    let mut seen = [0; 2];
    for p in places(&h.state().state) {
        let s = st(h);
        arm(s);
        let (hover, mark) = lit(s, p, mods);
        let light = hover.is_some() || mark;
        let before = work(s);
        assert_eq!(before, { lit(s, p, mods); work(s) }, "{what}: the light changes nothing");
        let revision = s.history.revision();
        pick_at(s, p, mods);
        let same = s.hover == hover;
        // Beside a marker of the work zero a click selects the model.
        let selects = s.pending.iter().any(|c| matches!(c, CommandKind::Select(Some(_))));
        s.drain_actions();
        let took = selects || work(s) != before;
        if light != took || !same {
            misses.push(format!("{what} at {p:?}: light {hover:?} mark {mark}, took {took}, same light {same}: {}", s.status));
        }
        seen[usize::from(!light)] += 1;
        // The next place finds the job as it was.
        if s.history.revision() != revision {
            s.pending.push_back(CommandKind::Undo);
            s.drain_actions();
        }
    }
    seen
}

/// The block of the job has no hole and no round edge, and a sheet is picked
/// from above: these picks look at a place where they can take something.
fn aim(h: &mut H, pick: Collector) {
    let (at, size, from) = match pick {
        Collector::HolePick | Collector::WcsCircle => {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/fig8.step");
            let s = st(h);
            s.pending.push_back(CommandKind::ImportFile(path));
            s.settle();
            s.hidden_models.push("Block".to_owned());
            let source = SrcRef::Entity("fig8".into());
            let hole = camcraft_app::operation::holes_of(&s.world, None, &source).expect("the part reads")[0];
            if pick == Collector::HolePick {
                s.pending.push_back(CommandKind::EditOperationLinks { name: "Drill1".into(), tool: None, src: Some(source) });
                s.drain_actions();
            }
            ([hole.xy.x, hole.xy.y + hole.radius, 0.5 * (hole.entry_z + hole.floor_z)], 2.0 * hole.radius, [0.0, -0.5, 0.866])
        }
        Collector::SheetTabs => ([30.0, 30.0, 30.0], 60.0, [0.0, 0.0, 1.0]),
        _ => return,
    };
    let cam = crate::viewport::Camera::frame(at, size).toward(from);
    st(h).cam = crate::viewport::Camera { projection: crate::viewport::ProjectionMode::Orthographic, ..cam };
    h.run_steps(3);
}

#[test]
fn each_armed_pick_lights_what_its_click_takes() {
    let mut misses = Vec::new();
    for pick in ALL {
        let mut h = walk::stage(pick);
        aim(&mut h, pick);
        let arm = |s: &mut State| {
            pick_collectors::activate(s, if pick == Collector::Measure { Collector::Boundary } else { Collector::Measure });
            crate::measure_pick::disarm(s);
            s.handle_bar.measure = Default::default();
            pick.arm_as_its_button(s);
        };
        for mods in [Mods::default(), Mods { shift: true, ..Mods::default() }] {
            let seen = walk_raster(&mut h, &format!("{pick:?} {mods:?}"), mods, &arm, &mut misses);
            h.run_steps(3); // the page shows the job of after the last undo
            println!("{pick:?} shift {}: {} lit, {} dark", mods.shift, seen[0], seen[1]);
            if seen[0] == 0 {
                misses.push(format!("{pick:?}: no place lights"));
            }
        }
    }
    assert!(misses.is_empty(), "{} misses\n{}", misses.len(), misses.join("\n"));
}

#[test]
fn each_boundary_row_lights_what_its_click_takes() {
    let mut misses = Vec::new();
    for row in [BoundaryPick::Include, BoundaryPick::Exclude, BoundaryPick::Open, BoundaryPick::DoNotTouch] {
        let mut h = walk::stage(Collector::Boundary);
        let clean = h.state().state.op_ui.area.clone();
        let arm = |s: &mut State| {
            s.op_ui.area = clean.clone();
            pick_collectors::arm_boundary(s, row);
        };
        for shift in [false, true] {
            let mods = Mods { shift, ..Mods::default() };
            let seen = walk_raster(&mut h, &format!("{row:?} shift {shift}"), mods, &arm, &mut misses);
            println!("{row:?} shift {shift}: {} lit, {} dark", seen[0], seen[1]);
        }
    }
    assert!(misses.is_empty(), "{} misses\n{}", misses.len(), misses.join("\n"));
}

#[test]
fn each_mode_of_an_operation_lights_what_its_click_takes() {
    let mut misses = Vec::new();
    for mode in [GeoPick::Face, GeoPick::Edge, GeoPick::Vertex] {
        for shift in [false, true] {
            let mut h = walk::stage(Collector::Boundary);
            let arm = |s: &mut State| {
                pick_collectors::activate(s, Collector::Measure);
                crate::measure_pick::disarm(s);
                s.geo_pick = mode;
            };
            let mods = Mods { shift, ..Mods::default() };
            let seen = walk_raster(&mut h, &format!("{mode:?} shift {shift}"), mods, &arm, &mut misses);
            println!("{mode:?} shift {shift}: {} lit, {} dark", seen[0], seen[1]);
        }
    }
    assert!(misses.is_empty(), "{} misses\n{}", misses.len(), misses.join("\n"));
}
