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
