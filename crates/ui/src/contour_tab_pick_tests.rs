//! #7882: the tab position pick over the page draft, without a window: the
//! count follows the list, each refusal changes nothing, the marks draw
//! only while the Passes group shows.
//! Provenance: our own tests over our own pick; no vendor material.

use super::*;
use camcraft_app::operation::Tilt;
use camcraft_app::path_picks::TAB_PICKS_MAX;
use camcraft_app::pick::PickTarget;

fn passes() -> State {
    let mut st = State::new();
    crate::egui_app::world::seed(&mut st);
    st.ui_target = UiTarget::Operation("Contour1".into());
    st.sync_ops_ui();
    show(&mut st, SEC_PASSES);
    st.properties_shown = true;
    st
}

fn show(st: &mut State, sec: usize) {
    st.op_tab = sec;
    st.op_groups.show_only(st.op_ui.params.kind(), sec);
}

fn hit(entity: &str, at: [f64; 3]) -> FeaturePick {
    FeaturePick { entity: entity.into(), target: PickTarget::Face { facet: 0, face: 0, sel: None }, at, surface: None }
}

fn tabs(p: &OpParams) -> (u32, Vec<[f64; 2]>) {
    let OpParams::Contour { picks, tab_count, .. } = p else { panic!("a Contour") };
    (*tab_count, picks.tabs.iter().map(|k| [k.xy.x, k.xy.y]).collect())
}

fn set_count(st: &mut State, n: u32) {
    if let OpParams::Contour { tab_count, .. } = &mut st.op_ui.params {
        *tab_count = n;
    }
}

#[test]
fn each_click_adds_one_position_and_the_count_follows() {
    let mut st = passes();
    set_count(&mut st, 4);
    arm(&mut st);
    assert!(collecting(&st) && crate::op_picks::collecting(&st), "the armed Passes group collects");
    take(&mut st, &hit("Block", [60.0, 18.0, 15.0]));
    assert_eq!(tabs(&st.op_ui.params), (1, vec![[60.0, 18.0]]));
    assert!(st.status.contains("in place of the 4 evenly spaced"), "{}", *st.status);
    take(&mut st, &hit("Block", [18.0, 0.0, 15.0]));
    assert_eq!(tabs(&st.op_ui.params), (2, vec![[60.0, 18.0], [18.0, 0.0]]));
    assert!(st.status.starts_with("2D Contour tab 2") && !st.status.contains("in place of"), "{}", *st.status);
    assert!(collecting(&st), "it stays armed for the next tab");
}

#[test]
fn removing_and_clearing_keep_the_part_held() {
    let mut p = passes().op_ui.params;
    for x in [1.0, 2.0, 3.0] {
        add(&mut p, Point2::new(x, 0.0)).expect("taken");
    }
    remove(&mut p, 1);
    assert_eq!(tabs(&p), (2, vec![[1.0, 0.0], [3.0, 0.0]]));
    remove(&mut p, 9);
    assert_eq!(tabs(&p).0, 2, "no such position: nothing changes");
    let mut cleared = p.clone();
    clear(&mut cleared);
    assert_eq!(tabs(&cleared), (2, vec![]), "clear spaces the same number evenly");
    remove(&mut p, 0);
    remove(&mut p, 0);
    assert_eq!(tabs(&p), (1, vec![]), "an emptied list leaves one evenly spaced tab, never none");
}

#[test]
fn a_refused_pick_says_why_and_changes_nothing() {
    let refused = |st: &mut State, found: FeaturePick, word: &str| {
        let before = st.op_ui.params.clone();
        arm(st);
        take(st, &found);
        assert!(st.status.contains(word), "{word}: {}", *st.status);
        assert_eq!(st.op_ui.params, before, "{word}: the draft is untouched");
    };
    let wall = || hit("Block", [60.0, 18.0, 15.0]);
    let mut st = passes();
    refused(&mut st, hit("Block", [f64::NAN, 18.0, 15.0]), "no finite position");
    refused(&mut st, hit("Block", [2.0e6, 18.0, 15.0]), "within 1 km");
    if let OpParams::Contour { picks, .. } = &mut st.op_ui.params {
        picks.start = vec![PathPick::xy(Point2::new(60.0, 30.0))];
    }
    refused(&mut st, wall(), "a start point is not taken with stated tab positions");
    let mut st = passes();
    if let OpParams::Contour { tilt, .. } = &mut st.op_ui.params {
        *tilt = Some(Tilt { basis_version: 1, a_deg: 15.0, b_deg: 0.0, origin: [0.0; 3] });
    }
    refused(&mut st, wall(), "tilted");
    let mut st = passes();
    for k in 0..TAB_PICKS_MAX {
        add(&mut st.op_ui.params, Point2::new(k as f64, 0.0)).expect("within the limit");
    }
    refused(&mut st, wall(), "at most 64");
}

#[test]
fn another_kind_takes_no_position() {
    let mut p = camcraft_app::operation::seed_params(camcraft_app::operation::OpType::Pocket.ordinal());
    let before = p.clone();
    assert!(add(&mut p, Point2::new(1.0, 2.0)).unwrap_err().contains("2D Contour only"));
    assert_eq!(p, before);
}

#[test]
fn the_pick_stops_when_its_button_is_not_drawn() {
    let mut st = passes();
    arm(&mut st);
    settle(&mut st);
    assert!(st.op_ui.picks.contour_tabs, "the Passes group is open: still armed");
    show(&mut st, crate::egui_app::op_tabs::SEC_LEADS);
    assert!(!collecting(&st), "a folded Passes group collects nothing");
    settle(&mut st);
    assert!(!st.op_ui.picks.contour_tabs, "and the next draw stops the pick");
}

#[test]
fn a_diamond_marks_each_position_while_the_passes_group_shows() {
    let mut st = passes();
    assert!(marks(&st, 1.5).is_empty(), "no position, no mark");
    for x in [18.0, 42.0] {
        add(&mut st.op_ui.params, Point2::new(x, 0.0)).expect("taken");
    }
    assert_eq!(marks(&st, 1.5).len(), 8, "four strokes for each of the two");
    show(&mut st, crate::egui_app::op_tabs::SEC_LEADS);
    assert!(marks(&st, 1.5).is_empty(), "hidden with the group");
}
