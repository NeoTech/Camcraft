//! Each height of each kind opens from Issues, and a pull says at once that the page refuses.
//! Provenance: our own tests; no vendor material.

use super::*;

/// Each height that a page draws, of each kind and one at a time, does not resolve: the button of
/// its Issues row opens the group of the heights.
#[test]
fn the_row_of_each_height_opens_the_group() {
    use super::super::height_unset as unset;
    use camcraft_app::operation::KindInfo;
    let mut h = heights(296.0);
    let first = h.state().state.op_ui.params.clone();
    let mut tried = std::collections::BTreeSet::new();
    let mut open = |h: &mut H, kind: OpType, what: &str| {
        no_source(h);
        let st = &mut h.state_mut().state;
        st.op_groups.set_open(kind, SEC_HEIGHTS, false);
        st.op_tab = crate::egui_app::op_tabs::SEC_GEO;
        h.run_steps(2);
        let hold = crate::egui_app::issues_card::page_reasons::holds(&h.state().state).into_iter().find(|x| x.section == SEC_HEIGHTS);
        // A height that the generator of the kind does not read has no row.
        let Some(hold) = hold else { return };
        let ctx = h.ctx.clone();
        let key = hold.field.unwrap_or_else(|| panic!("{what}: no field for {:?}", hold.why));
        crate::egui_app::issues_card::refusal_field::open(&mut h.state_mut().state, &ctx, "Contour1", key);
        h.run_steps(5);
        let st = &h.state().state;
        assert!(st.op_tab == SEC_HEIGHTS && (!crate::op_groups::plan_b(kind) || st.op_groups.is_open(kind, SEC_HEIGHTS)), "{what}: {:?} by {key:?} leaves the heights closed", hold.why);
        tried.insert((what.to_owned(), hold.why));
    };
    for (ki, k) in KindInfo::ALL.iter().enumerate() {
        for n in 0..8 {
            let st = &mut h.state_mut().state;
            st.op_ui.params = crate::operations::retype(&first, ki);
            let kind = st.op_ui.params.kind();
            if !crate::egui_app::op_tabs::has_section(kind, SEC_HEIGHTS) {
                break;
            }
            st.op_groups.set_open(kind, SEC_HEIGHTS, true);
            st.op_tab = SEC_HEIGHTS;
            h.run_steps(3);
            unset::ask(n);
            h.run_steps(1);
            if !unset::done() {
                break;
            }
            open(&mut h, kind, k.label);
        }
    }
    let st = &mut h.state_mut().state;
    st.op_ui.params = crate::operations::retype(&first, KindInfo::ALL.iter().position(|k| k.label == "Face").expect("Face"));
    if let OpParams::Face { floor_stock, stepdown, .. } = &mut st.op_ui.params {
        (*floor_stock, *stepdown) = (0.5, None);
    }
    open(&mut h, OpType::Face, "Face floor stock");
    assert!(tried.iter().any(|(w, _)| w == "Face floor stock"), "the floor stock is refused");
    assert!(tried.len() > 60, "the walk opens {} heights", tried.len());
}

/// A pull takes the number past what the tool can cut: the page says so while the button is down.
#[test]
fn a_pull_that_makes_the_page_refuse_says_so_at_once() {
    // A short answer is live. On a busy computer a real one can take longer, and then it waits (`pocket_pull`).
    crate::height_memo::pocket_fit::takes(std::time::Duration::from_millis(1));
    let mut h = super::super::structural::pocket_fit::pocket_of_12(0.0);
    h.set_size(Vec2::new(1366.0, 1400.0));
    h.state_mut().dock.set_width(&Tab::Properties, 420.0);
    let st = &mut h.state_mut().state;
    st.op_groups.show_only(OpType::Pocket, SEC_PASSES);
    st.op_tab = SEC_PASSES;
    h.run_steps(5);
    let leave = |h: &H| if let OpParams::Pocket { stock_to_leave, .. } = h.state().state.op_ui.params { stock_to_leave } else { f64::NAN };
    let refuses = |h: &H| says(h, "Generate will be refused");
    assert!(!refuses(&h) && leave(&h) == 0.0);
    let from = h.query_all_by_role_and_label(Role::SpinButton, "Stock to leave").next().expect("the field").rect().left_center() + Vec2::new(20.0, 0.0);
    h.event(egui::Event::PointerMoved(from));
    h.run_steps(2);
    h.event(egui::Event::PointerButton { pos: from, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
    h.run_steps(1);
    for i in 1..=40 {
        h.event(egui::Event::PointerMoved(from - Vec2::new(0.0, 4.0 * i as f32)));
        h.run_steps(2);
        // A pocket of 12 and a tool of 10: 1 on each wall is the most.
        assert_eq!(refuses(&h), leave(&h) > 1.0, "{} on each wall", leave(&h));
    }
    assert!(leave(&h) > 1.0, "{}", leave(&h));
}

/// Two rows of one page have two names, also those under a box that is off at first.
#[test]
fn the_dwell_of_a_corner_has_a_name_of_its_own() {
    use camcraft_app::operation::KindInfo;
    for wide in [160.0, 296.0] {
        let mut h = heights(wide);
        let ki = KindInfo::ALL.iter().position(|k| k.label == "Plasma Profile").expect("the kind");
        let st = &mut h.state_mut().state;
        st.op_ui.params = crate::operations::retype(&st.op_ui.params.clone(), ki);
        st.op_tab = SEC_PASSES;
        h.run_steps(4);
        for name in ["Corner rule", "Corner dwell"] {
            h.get_by_role_and_label(Role::CheckBox, name).click_accesskit();
            h.run_steps(3);
        }
        let all: Vec<String> = said(&h).into_iter().map(|t| t.words).collect();
        assert_eq!(all.iter().filter(|t| *t == "Corner dwell").count(), 1, "{wide}: {all:?}");
        assert!(all.iter().any(|t| t == "Dwell time"), "{wide}: {all:?}");
    }
}

/// The list of the materials beside a button is narrow: no two of them read the same.
#[test]
fn two_materials_beside_a_button_never_read_the_same() {
    use camcraft_app::tools::WorkMaterial;
    let names: Vec<&'static str> = WorkMaterial::ALL.iter().map(|m| m.label()).collect();
    let names: &'static [&'static str] = names.leak();
    for width in [148.0, 214.0] {
        let shown: Vec<String> = (0..names.len()).map(|at| {
            let mut h = Harness::builder().with_size(Vec2::new(500.0, 100.0)).build_ui_state(
                move |ui, idx: &mut usize| {
                    ui.set_max_width(width);
                    layout::card(ui, |ui| ui.horizontal(|ui| {
                        let r = crate::egui_app::fields_search::search_combo(ui, "material", idx, names);
                        fields::named(r, "Material");
                        layout::small_button(ui, "Remove");
                    }));
                },
                at,
            );
            h.run_steps(3);
            let all = texts(&h);
            let list = h.get_by_role(Role::ComboBox).rect();
            let t = all.iter().find(|t| list.contains(t.at.center())).expect("the closed list");
            assert!(t.shown().contains_rect(t.at.shrink(1.0)), "{width}: {:?} is cut", t.words);
            // What the widget itself cuts is not in the words of the text.
            if t.elided() { format!("{} cut by the widget", t.words.chars().take(6).collect::<String>()) } else { t.words.clone() }
        }).collect();
        for (i, a) in shown.iter().enumerate() {
            assert!(!shown[i + 1..].contains(a), "{width}: {a:?} stands for two materials of {names:?}");
        }
    }
}

#[test]
fn a_step_of_a_whole_number_is_a_whole_number() {
    use crate::egui_app::fields::numeric::drag::steps;
    assert_eq!(steps(1.0, "", true), "up is more \u{b7} step 1 \u{b7} Shift is slower");
    assert_eq!(steps(0.1, "", true), "up is more \u{b7} step 1 \u{b7} Shift is slower");
    assert_eq!(steps(10.0, " rpm", true), "up is more \u{b7} step 10 rpm \u{b7} Shift 1 rpm");
    assert_eq!(steps(0.1, " mm", false), "up is more \u{b7} step 0.1 mm \u{b7} Shift 0.01 mm");
}
