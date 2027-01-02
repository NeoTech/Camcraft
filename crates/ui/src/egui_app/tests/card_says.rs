//! What a card must still say when it is narrow, and what it says of a page with edits: two
//! names of one list never read the same, a refusal and the count of the edits do not go away,
//! and each height names its own zero and its own reason.
//! Gate map: covers ui::egui_app::layout::{short_form, card_parts}, op_page::actions,
//! heights_page, issues_card::page_reasons and panes::ribbon_row.
//! Provenance: our own tests; no vendor material.

use egui::accesskit::Role;

use camcraft_app::operation::{Height, HeightReference, OpType};
use camcraft_app::setup;

use super::card_walk::{Text, texts};
use super::pane_fold::H;
use super::*;
use crate::egui_app::fields;
use crate::egui_app::layout;
use crate::egui_app::op_tabs::{SEC_HEIGHTS, SEC_PASSES};
use crate::setup_groups::HomeGroup;
use crate::state::SetupPage;

mod each_height;

fn pane(h: &H) -> egui::Rect {
    h.get_by_role_and_label(Role::Pane, "Properties").rect()
}

/// The texts of the Properties pane.
fn said(h: &H) -> Vec<Text> {
    let at = pane(h).expand(2.5);
    texts(h).into_iter().filter(|t| at.contains(t.at.center())).collect()
}

fn says(h: &H, words: &str) -> bool {
    said(h).iter().any(|t| t.words.contains(words))
}

/// A card of `width` points with a list of `names` that shows the one at `at`.
fn shown(width: f32, names: &'static [&'static str], at: usize) -> String {
    let mut h = Harness::builder().with_size(Vec2::new(500.0, 100.0)).build_ui_state(
        move |ui, idx: &mut usize| {
            ui.set_max_width(width);
            layout::card(ui, |ui| layout::prop_row(ui, "", |ui| fields::combo(ui, "list", idx, names)));
        },
        at,
    );
    h.run_steps(3);
    let all: Vec<String> = texts(&h).into_iter().map(|t| t.words).collect();
    assert_eq!(all.len(), 1, "{all:?}");
    all[0].clone()
}

#[test]
fn two_names_of_one_list_never_read_the_same() {
    const LISTS: [&[&str]; 4] = [
        &["Tap", "Tap (floating holder)", "Tap (rigid, chip break)"],
        &["ROUGH_123456789012345678901234", "FINISH_123456789012345678901234"],
        &["Top of stock", "Top of model", "Top of the part that is cut before"],
        &["PLATE_NUMBER_12_SIDE_A_FIRST_OPERATION", "PLATE_NUMBER_12_SIDE_B_FIRST_OPERATION"],
    ];
    for list in LISTS {
        for width in (110..=300).step_by(10) {
            let all: Vec<String> = (0..list.len()).map(|i| shown(width as f32, list, i)).collect();
            for (i, a) in all.iter().enumerate() {
                assert!(a.chars().any(char::is_alphanumeric), "{width}: {:?} reads {a:?}", list[i]);
                assert!(!all[i + 1..].contains(a), "{width}: two of {list:?} read {a:?}");
            }
        }
    }
}

#[test]
fn the_ribbon_tells_two_setups_with_long_names_apart() {
    let mut h = shell_harness();
    h.set_size(Vec2::new(1366.0, 768.0));
    let long = "W".repeat(10_000);
    let names = ["WWWWWWWWWWWW-A".to_owned(), "WWWWWWWWWWWW-B".to_owned(), long];
    for name in &names {
        h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: Some(name.clone()), datum_from: None });
        h.run_steps(2);
    }
    let ribbon = |h: &H| texts(h).into_iter().filter(|t| t.at.bottom() < 130.0 && t.at.center().x < 200.0).collect::<Vec<_>>();
    let mut seen = Vec::new();
    for name in &names {
        h.state_mut().state.run(CommandKind::ActivateSetup(Some(name.clone())));
        h.run_steps(3);
        assert_eq!(setup::active(&h.state().state.world).as_ref(), Some(name));
        let caption = ribbon(&h).into_iter().find(|t| t.words.starts_with('W')).expect("the caption").words;
        assert!(!seen.contains(&caption), "{caption:?} stands for two setups: {seen:?}");
        seen.push(caption);
    }
}

/// The page of a setup in a pane of `wide` points with `group` open.
fn setup_page(sh: ShellUi, wide: f32, group: HomeGroup) -> H {
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 4200.0)).build_ui_state(frame, sh);
    h.run_steps(3);
    h.state_mut().dock.set_width(&Tab::Properties, wide);
    crate::actions::target(&mut h.state_mut().state, UiTarget::SetupNode("Setup1".into(), SetupPage::Settings));
    let folds = &mut h.state_mut().state.setup_groups;
    HomeGroup::ALL.iter().for_each(|g| folds.set_open(*g, *g == group));
    h.run_steps(5);
    h
}

#[test]
fn an_offset_that_the_post_cannot_write_says_so_at_each_width() {
    for wide in [160, 200, 226, 262, 296, 420] {
        let mut sh = super::setup_page_fit::job();
        let st = &mut sh.state;
        st.run(CommandKind::SelectPostNamed("Tormach PathPilot".into()));
        st.run(CommandKind::SetSetupWorkOffset { setup: "Setup1".into(), slot: Some(8) });
        st.run(CommandKind::SelectPostBuiltin);
        let h = setup_page(sh, wide as f32, HomeGroup::WorkZero);
        let words: Vec<String> = said(&h).into_iter().map(|t| t.words).collect();
        assert!(words.iter().any(|w| w.contains("not on this post") && !w.contains("fix")), "{wide}: {words:?}");
    }
}

#[test]
fn the_word_in_a_field_of_the_vise_stands_at_each_width() {
    let mut h = setup_page(super::setup_page_fit::job(), 160.0, HomeGroup::Workholding);
    for wide in (160..=420).step_by(4) {
        h.state_mut().dock.set_width(&Tab::Properties, wide as f32);
        h.run_steps(3);
        assert!(said(&h).iter().any(|t| t.words == "automatic"), "{wide}: the opening of the jaws is automatic");
    }
}

/// The page of Contour1 in a pane of `wide` points with its heights open.
fn heights(wide: f32) -> H {
    let mut h = super::contour_page::contour();
    h.set_size(Vec2::new(1366.0, 1800.0));
    h.state_mut().dock.set_width(&Tab::Properties, wide);
    let st = &mut h.state_mut().state;
    st.op_groups.show_only(st.op_ui.params.kind(), SEC_HEIGHTS);
    st.op_tab = SEC_HEIGHTS;
    h.run_steps(4);
    h
}

/// The words beside the buttons of the page.
fn beside_the_buttons(h: &H) -> Vec<Text> {
    let at = pane(h);
    let foot = h.query_all_by_role_and_label(Role::Button, "Close").map(|n| n.rect()).find(|r| at.expand(2.5).contains(r.center())).expect("its button");
    said(h).into_iter().filter(|t| (t.at.center().y - foot.center().y).abs() < 8.0 && t.at.right() <= foot.left() + 0.5).collect()
}

#[test]
fn the_count_of_the_edits_never_goes_away() {
    for edits in [1, 2] {
        let mut h = heights(160.0);
        if let OpParams::Contour { stepdown, tab_width, .. } = &mut h.state_mut().state.op_ui.params {
            *stepdown += 1.0;
            *tab_width += f64::from(edits - 1);
        }
        for wide in (160..=420).step_by(4) {
            h.state_mut().dock.set_width(&Tab::Properties, wide as f32);
            h.run_steps(3);
            let words = beside_the_buttons(&h);
            assert_eq!(words.len(), 1, "{wide}: beside the buttons");
            assert!(words[0].words.starts_with(&edits.to_string()), "{wide}: {:?} for {edits}", words[0].words);
            assert!(words[0].shown().contains_rect(words[0].at.shrink(1.0)) && words[0].at.left() >= pane(&h).left() - 1.0, "{wide}: {:?} is cut", words[0].words);
            assert!(h.query_by_label_contains(&format!("{edits} edit")).is_some(), "{wide}: a screen reader reads the whole line");
        }
    }
    // A field with the focus and no edit has no count, and no mark that looks like one.
    let mut h = heights(160.0);
    h.get_by_role_and_label(Role::SpinButton, "Stepdown").click();
    h.run_steps(3);
    assert!(!h.state().state.has_page_edits());
    assert!(beside_the_buttons(&h).iter().all(|t| t.words.chars().any(char::is_alphabetic)), "{:?}", beside_the_buttons(&h).iter().map(|t| &t.words).collect::<Vec<_>>());
}

/// A name that ends with a bracket is whole beside the Z.
#[test]
fn a_z_keeps_each_letter_of_the_name_of_its_setup() {
    for wide in [160.0, 420.0] {
        let mut h = heights(wide);
        let names = ["A)", "B in C of D)"];
        for name in names {
            h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: Some(name.into()), datum_from: None });
            h.run_steps(3);
        }
        for name in names {
            let w = &h.state().state.world;
            let world = crate::egui_app::heights_row::zero_name(w, Some(name));
            assert!(world.ends_with(&format!("of {name}")), "{world}");
            let op = |h: &mut H| crate::actions::target(&mut h.state_mut().state, UiTarget::Operation("Contour1".into()));
            h.state_mut().state.run(CommandKind::SetOperationSetup { name: "Contour1".into(), setup: Some(name.into()) });
            op(&mut h);
            let st = &mut h.state_mut().state;
            st.op_groups.show_only(OpType::Contour, SEC_HEIGHTS);
            st.op_tab = SEC_HEIGHTS;
            h.run_steps(4);
            let all: Vec<String> = said(&h).into_iter().map(|t| t.words).collect();
            // Inside the field as it is, or under it in the brackets of the line.
            let whole = [format!("in G54 of {name}"), format!("in G54 of {name})")];
            let named = all.iter().filter(|t| if t.starts_with('(') { t.ends_with(&whole[1]) } else { t.ends_with(&whole[0]) }).count();
            // The top; the new setup has no stock, so the other heights do not resolve.
            assert!(named >= 1, "{wide}: {all:?}");
        }
    }
}

#[test]
fn a_z_names_its_setup_where_two_setups_share_the_offset() {
    for wide in [160.0, 226.0, 296.0, 420.0] {
        let mut h = heights(wide);
        assert!(!says(&h, "of Setup1"), "{wide}: one setup needs no name");
        // The first command names the setup that is there.
        for _ in 0..2 {
            h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
            h.run_steps(4);
        }
        let w = &h.state().state.world;
        let slots: Vec<_> = setup::names(w).into_iter().map(|n| (setup::wcs_slot(w, Some(&n)), n)).collect();
        crate::actions::target(&mut h.state_mut().state, UiTarget::Operation("Contour1".into()));
        h.run_steps(4);
        let named = said(&h).iter().filter(|t| t.words.contains("Z ") && t.words.contains("in G54 of Setup1")).count();
        assert!(named >= 3, "{wide}, {slots:?}: {:?}", said(&h).iter().map(|t| t.words.clone()).collect::<Vec<_>>());
    }
}

/// The page takes its geometry from a model that is not there: no height of the selection resolves.
fn no_source(h: &mut H) {
    let ui = &mut h.state_mut().state.op_ui;
    ui.geo.clear();
    (ui.src_kind, ui.src_name) = (1, "gone".into());
}

#[test]
fn each_height_that_does_not_resolve_says_so_in_the_warning_colour() {
    for wide in [160.0, 226.0, 296.0, 420.0] {
        let mut h = heights(wide);
        if let OpParams::Contour { top_z, bottom_z, .. } = &mut h.state_mut().state.op_ui.params {
            *top_z = Height { reference: HeightReference::TopOfSelection, offset: 1.0 };
            *bottom_z = Height { reference: HeightReference::BottomOfSelection, offset: 0.0 };
        }
        no_source(&mut h);
        h.run_steps(4);
        let all = said(&h);
        let words: Vec<&Text> = all.iter().filter(|t| t.words.starts_with("unresolved") || t.words.starts_with("(unresolved")).collect();
        assert_eq!(words.len(), 2, "{wide}: {:?}", all.iter().map(|t| &t.words).collect::<Vec<_>>());
        let plain = all.iter().find(|t| t.words == "Offset").expect("a label").ink;
        for t in words {
            let [r, g, b, _] = t.ink.to_array();
            assert!(t.ink != plain && r > b.saturating_add(40) && r >= g, "{wide}: {:?} is {:?}", t.words, t.ink);
        }
    }
}

#[test]
fn open_in_issues_opens_the_group_of_the_height() {
    let mut h = heights(296.0);
    if let OpParams::Contour { top_z, .. } = &mut h.state_mut().state.op_ui.params {
        *top_z = Height { reference: HeightReference::TopOfSelection, offset: 1.0 };
    }
    no_source(&mut h);
    let st = &mut h.state_mut().state;
    st.op_groups.show_only(OpType::Contour, SEC_PASSES);
    st.op_tab = SEC_PASSES;
    h.run_steps(3);
    assert!(!says(&h, "From"), "the heights are folded");
    let row = crate::egui_app::issues_card::rows::collect(&h.state().state).into_iter().find(|r| r.cause.contains("Generate will be refused")).expect("its row");
    let crate::egui_app::issues_card::rows::Fix::Field(name, key) = row.fix else { panic!("{:?}", row.fix) };
    let ctx = h.ctx.clone();
    crate::egui_app::issues_card::refusal_field::open(&mut h.state_mut().state, &ctx, &name, key);
    h.run_steps(5);
    assert!(says(&h, "From"), "the heights are open");
}

/// A note that says what "Auto" took, and for what: the list shows it, or the line under it.
#[test]
fn what_auto_took_keeps_the_depth_that_it_was_picked_for() {
    for width in (148..=408).step_by(20) {
        let mut h = Harness::builder().with_size(Vec2::new(500.0, 100.0)).build_ui_state(
            move |ui, idx: &mut usize| {
                ui.set_max_width(width as f32);
                layout::card(ui, |ui| {
                    layout::prop_row(ui, "Cycle", |ui| fields::combo(ui, "cycle", idx, &["Auto", "Drill"]));
                    layout::consequence(ui, "Auto -> Drill for this tool and a depth of 3.000");
                });
            },
            0,
        );
        h.run_steps(3);
        let all: Vec<String> = texts(&h).into_iter().map(|t| t.words).collect();
        assert!(all.iter().any(|t| t.contains("Drill") && t.contains("3.000")), "{width}: {all:?}");
    }
}

#[test]
fn the_arrow_of_an_optional_part_folds_it() {
    for width in [148.0, 284.0] {
        let mut h = Harness::builder().with_size(Vec2::new(500.0, 200.0)).build_ui_state(
            move |ui, on: &mut bool| {
                ui.set_max_width(width);
                layout::card(ui, |ui| layout::group(ui, "Rest machining", Some(on), |ui| ui.label("inside")));
            },
            true,
        );
        h.run_steps(3);
        assert!(h.query_by_label("inside").is_some());
        let words = texts(&h).into_iter().find(|t| t.words == "Rest machining").expect("the title").at;
        let x = if width < 200.0 { width - 9.0 } else { 9.0 };
        let arrow = h.output().shapes.iter().map(|s| s.shape.visual_bounding_rect()).filter(|r| r.is_finite() && r.width() < 14.0 && r.width() > 3.0 && (r.center().y - words.center().y).abs() < 6.0)
            .min_by(|a, b| (a.center().x - x).abs().total_cmp(&(b.center().x - x).abs())).expect("the arrow").center();
        for open in [false, true] {
            h.event(egui::Event::PointerMoved(arrow));
            for pressed in [true, false] {
                h.event(egui::Event::PointerButton { pos: arrow, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
                h.run_steps(2);
            }
            assert_eq!(h.query_by_label("inside").is_some(), open, "{width}: a click on the arrow at {arrow:?}");
            assert!(*h.state(), "the feature stays on");
        }
    }
}

#[test]
fn a_step_and_an_infinity_read_as_they_are() {
    use crate::egui_app::fields::numeric::{at_least, drag::step, fixed};
    for (v, text) in [(0.1, "0.1"), (0.01, "0.01"), (0.1 / 25.4, "0.0039"), (0.0001, "0.0001"), (0.0001 / 10.0, "0.00001"), (10.0, "10")] {
        assert_eq!(step(v), text);
    }
    assert_eq!((fixed(f64::NEG_INFINITY, 3), fixed(f64::INFINITY, 3), at_least(f64::NEG_INFINITY, 3)), ("-inf".into(), "inf".into(), "-inf".into()));
    assert_eq!((fixed(-0.0, 3), fixed(-1e-9, 3)), ("0.000".into(), "-1e-9".into()));
}
