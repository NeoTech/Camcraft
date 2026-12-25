//! #7882: the 2D Contour's tab positions on its page, in the whole window:
//! real viewport clicks on the seed's 60 x 60 x 30 block place the tabs,
//! Generate leaves each one uncut where it was clicked, undo brings the old
//! operation back, and the page lists, edits, removes and clears them.
//! Provenance: our own viewport-pick test over our own shell; no vendor
//! material consulted.

use super::*;
use crate::egui_app::op_tabs::{SEC_LEADS, SEC_PASSES};

const TAB_WIDTH: f64 = 6.0;

fn stated(p: &OpParams) -> (u32, Vec<Point2>) {
    let OpParams::Contour { picks, tab_count, .. } = p else { panic!("a Contour") };
    (*tab_count, picks.tabs.iter().map(|k| k.xy).collect())
}

fn draft(h: &Harness<'static, ShellUi>) -> (u32, Vec<Point2>) {
    stated(&h.state().state.op_ui.params)
}

fn live(h: &Harness<'static, ShellUi>) -> (u32, Vec<Point2>) {
    let st = &h.state().state;
    let e = model::find_by_name(&st.world, "Contour1").expect("Contour1");
    stated(&model::operation_of(&st.world, &e).expect("an operation").params)
}

/// The window on Contour1's Passes group.
fn open_passes() -> Harness<'static, ShellUi> {
    let mut h = shell_harness();
    crate::actions::target(&mut h.state_mut().state, UiTarget::Operation("Contour1".into()));
    h.run_steps(2);
    let st = &mut h.state_mut().state;
    st.op_groups.show_only(st.op_ui.params.kind(), SEC_PASSES);
    st.op_tab = SEC_PASSES;
    if let OpParams::Contour { tab_width, tab_height, .. } = &mut st.op_ui.params {
        (*tab_width, *tab_height) = (TAB_WIDTH, 2.0);
    }
    h.run_steps(2);
    h
}

fn commit(h: &mut Harness<'static, ShellUi>, button: &str) {
    h.get_by_label(button).click();
    h.run();
    h.state_mut().state.drain_actions();
    h.run();
}

/// The lowest cut of the live path within `half` of `at`, measured along the
/// wall that `at` is on (`along`: 0 for X, 1 for Y).
fn lowest_beside(h: &Harness<'static, ShellUi>, at: [f64; 2], along: usize, half: f64) -> f64 {
    let st = &h.state().state;
    let e = model::find_by_name(&st.world, "Contour1").expect("Contour1");
    let path = model::toolpath_of(&st.world, &e).expect("a path").path.clone();
    let mut low = f64::INFINITY;
    for m in path.moves.iter().filter(|m| !matches!(m.kind, camcraft_app::cl::MoveKind::Rapid)) {
        for i in 0..=400 {
            let t = f64::from(i) / 400.0;
            let p = [m.from.x + (m.to.x - m.from.x) * t, m.from.y + (m.to.y - m.from.y) * t];
            let across = (p[1 - along] - at[1 - along]).abs();
            if (p[along] - at[along]).abs() <= half && across < 20.0 {
                low = low.min(m.from.z + (m.to.z - m.from.z) * t);
            }
        }
    }
    low
}

#[test]
fn a_clicked_wall_keeps_its_tab_there_and_undo_brings_the_old_operation_back() {
    let mut h = open_passes();
    let before = live(&h);
    let (px, wall) = visible_side_wall(h.state());
    press(&mut h, "Pick tabs");
    assert!(h.query_by_label_contains("Picking tab positions -").is_some(), "the banner says what a click does");
    click_viewport(&mut h, px);
    let (count, at) = draft(&h);
    assert_eq!((count, at.len()), (1, 1), "{}", *h.state().state.status);
    assert!((at[0].x - wall[0]).abs() < 0.5 && (at[0].y - wall[1]).abs() < 0.5, "{at:?} on {wall:?}");
    assert_eq!(live(&h), before, "a click edits the draft only");
    assert!(h.query_by_label("1 stated").is_some(), "the count reads the list");

    commit(&mut h, "Generate");
    assert_eq!(live(&h), (1, at), "{}", *h.state().state.status);
    assert!(!h.state().state.op_ui.picks.contour_tabs, "Generate stops the pick");
    // The wall runs along Y when its outward normal is X.
    let along = usize::from(wall[0] == 0.0 || wall[0] == 60.0);
    let mut beside = [wall[0], wall[1]];
    let bridge = lowest_beside(&h, beside, along, TAB_WIDTH * 0.5);
    beside[along] = 60.0 - beside[along];
    let floor = lowest_beside(&h, beside, along, TAB_WIDTH * 0.5);
    assert!(bridge.is_finite() && floor.is_finite(), "the wall is cut at both places: {bridge}, {floor}");
    assert!(bridge >= floor + 2.0 - 1e-6, "the tab stands 2 mm over the floor where it was clicked: {bridge} over {floor}");

    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(2);
    assert_eq!(live(&h), before, "undo brings the old operation back");
}

#[test]
fn the_page_lists_edits_removes_and_clears_the_positions() {
    let mut h = open_passes();
    assert!(h.query_by_label("Clear tab positions").is_none(), "nothing to clear yet");
    assert!(h.query_by_label_contains("spaced evenly round each closed ring").is_some());
    press(&mut h, "Add tab position");
    press(&mut h, "Add tab position");
    assert_eq!(draft(&h), (2, vec![Point2::new(0.0, 0.0); 2]));
    for row in ["Tab 1 X", "Tab 1 Y", "Tab 2 X", "Tab 2 Y"] {
        assert!(h.query_by_label(row).is_some(), "{row} is listed");
    }
    if let OpParams::Contour { picks, .. } = &mut h.state_mut().state.op_ui.params {
        picks.tabs[1].xy = Point2::new(18.0, 0.0);
    }
    h.run_steps(2);
    press(&mut h, "Remove tab 1");
    assert_eq!(draft(&h), (1, vec![Point2::new(18.0, 0.0)]));
    commit(&mut h, "Apply");
    assert_eq!(live(&h), (1, vec![Point2::new(18.0, 0.0)]));
    press(&mut h, "Clear tab positions");
    assert_eq!(draft(&h), (1, vec![]));
    commit(&mut h, "Apply");
    assert_eq!(live(&h), (1, vec![]), "the clear is applied like any edit");
}

#[test]
fn a_start_point_beside_the_positions_is_named_on_the_page() {
    let mut h = open_passes();
    press(&mut h, "Add tab position");
    assert!(h.query_by_label_contains("a start point is not taken").is_none());
    if let OpParams::Contour { picks, .. } = &mut h.state_mut().state.op_ui.params {
        picks.start = vec![camcraft_app::path_picks::PathPick::xy(Point2::new(60.0, 18.0))];
    }
    h.run_steps(2);
    assert!(h.query_by_label_contains("a start point is not taken with stated tab positions").is_some());
}

#[test]
fn folding_the_passes_group_stops_the_pick() {
    let mut h = open_passes();
    let (px, _) = visible_side_wall(h.state());
    press(&mut h, "Pick tabs");
    let st = &mut h.state_mut().state;
    st.op_groups.show_only(st.op_ui.params.kind(), SEC_LEADS);
    st.op_tab = SEC_LEADS;
    h.run_steps(2);
    click_viewport(&mut h, px);
    assert_eq!(draft(&h).1, vec![], "no position is added off the Passes group");
    assert!(!h.state().state.op_ui.picks.contour_tabs);
}

#[test]
fn the_second_click_of_a_double_click_adds_no_second_tab() {
    let mut h = open_passes();
    let (px, _) = visible_side_wall(h.state());
    press(&mut h, "Pick tabs");
    let st = &mut h.state_mut().state;
    for double in [false, true] {
        crate::feature_click::click(st, [px.x, px.y], crate::interact::Mods { double, ..Default::default() });
    }
    assert_eq!(draft(&h).1.len(), 1, "one double-click is one tab");
}
