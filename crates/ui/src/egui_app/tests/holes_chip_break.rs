//! #9295: the Drill page's "Chip-break retract" row: drawn for the Peck cycle and for Auto (or
//! while a retract is stated). With none stated the row says that the control sets the hop; a
//! click there writes the hop that the path has always shown into the page draft, and the way
//! back writes none. The value then edits through the operation command, which refuses by name
//! what makes no chain.
use super::*;
use camcraft_app::drilling::CycleChoice;

use super::super::holes_page::chip_break::{AXIS_HINT, DERIVED, LABEL, MARK, TIP, TOGGLE};
use super::super::op_tabs::SEC_PASSES;
use egui::accesskit::{Role, Toggled};
use egui_kittest::kittest::NodeT;

fn page() -> Harness<'static, ShellUi> {
    page_at(Vec2::new(1600.0, 1100.0))
}

fn page_at(size: Vec2) -> Harness<'static, ShellUi> {
    let mut h = Harness::builder()
        .with_size(size)
        .build_ui_state(frame, ShellUi::seeded());
    let st = &mut h.state_mut().state;
    rack(st, &["DR-0400"]);
    let index = camcraft_app::operation::ALL_LABELS.iter().position(|s| *s == "Drill").unwrap();
    st.pending.push_back(CommandKind::CreateOperation {
        name: "Drill".into(),
        tool: "DR-0400".into(),
        src: SrcRef::Stock,
        params: crate::operations::quick_params(index),
    });
    st.drain_actions();
    crate::actions::target(st, UiTarget::Operation("Drill".into()));
    st.op_tab = SEC_PASSES;
    h.run_steps(3);
    h
}

fn set_cycle(h: &mut Harness<'static, ShellUi>, c: CycleChoice) {
    if let OpParams::Drill { cycle, .. } = &mut h.state_mut().state.op_ui.params {
        *cycle = c;
    }
    h.run_steps(3);
}

/// With `CAMCRAFT_9295_EVIDENCE_DIR` set, the page is also rendered to `<dir>/<name>.png`.
fn shot(h: &mut Harness<'static, ShellUi>, name: &str) {
    if let Some(dir) = std::env::var_os("CAMCRAFT_9295_EVIDENCE_DIR") {
        let _gpu = crate::headless_gpu::gpu_guard();
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).expect("evidence dir");
        h.render().expect("render").save(dir.join(format!("{name}.png"))).expect("save image");
    }
}

fn retract(h: &Harness<'static, ShellUi>) -> Option<f64> {
    match &h.state().state.op_ui.params {
        OpParams::Drill { chip_break, .. } => chip_break.retract,
        _ => panic!("a Drill page"),
    }
}

/// The switch of the row: on while the control sets the hop. `None` while the row is not drawn.
fn control(h: &Harness<'static, ShellUi>) -> Option<bool> {
    let n = h.query_by_role_and_label(Role::CheckBox, TOGGLE)?;
    Some(n.accesskit_node().toggled() == Some(Toggled::True))
}

fn flip(h: &mut Harness<'static, ShellUi>) {
    h.get_by_role_and_label(Role::CheckBox, TOGGLE).click();
    h.run_steps(3);
}

/// The texts that are painted cut off with an ellipsis.
fn cut(h: &Harness<'static, ShellUi>) -> Vec<String> {
    fn walk(shape: &egui::Shape, out: &mut Vec<String>) {
        match shape {
            egui::Shape::Text(t) if t.galley.elided => out.push(t.galley.text().to_owned()),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    h.output().shapes.iter().for_each(|s| walk(&s.shape, &mut out));
    out
}

#[test]
fn the_row_shows_for_peck_and_auto_only_and_states_nothing_by_default() {
    let _g = snapshot_guard();
    let mut h = page();
    assert_eq!(control(&h), Some(true), "Auto: the row, and the control sets the hop; {:?}", structural::painted(&h));
    assert_eq!(retract(&h), None, "none stated by default");
    for c in [CycleChoice::Drill, CycleChoice::Deep, CycleChoice::Tap] {
        set_cycle(&mut h, c);
        assert!(control(&h).is_none() && h.query_by_label(LABEL).is_none(), "{c:?}: no row");
    }
    set_cycle(&mut h, CycleChoice::Peck);
    assert_eq!(control(&h), Some(true), "Peck: the row; {:?}", structural::painted(&h));
    let says = format!("{TOGGLE} \u{b7} {DERIVED}");
    let texts = structural::painted(&h);
    let (row, dwell) = (structural::at(&texts, LABEL), structural::at(&texts, "Dwell at bottom"));
    assert!((structural::at(&texts, &says).y - row.y).abs() < 12.0, "what stands in the field's place: {texts:?}");
    assert!(row.y > dwell.y && row.y - dwell.y < 60.0, "the row under the dwell: {row:?} {dwell:?}");
    shot(&mut h, "peck-none-stated");
}

#[test]
fn a_click_states_the_hop_that_the_path_shows_and_the_way_back_states_none() {
    let _g = snapshot_guard();
    let mut h = page();
    set_cycle(&mut h, CycleChoice::Peck);
    flip(&mut h);
    assert_eq!(retract(&h), Some(camcraft_app::cl::CHIP_BREAK_DEFAULT_RETRACT), "stated: the hop that the path has always shown");
    assert_eq!(control(&h), Some(false));
    assert!(h.query_by_role_and_label(Role::SpinButton, LABEL).is_some(), "the field; {:?}", structural::painted(&h));
    shot(&mut h, "peck-retract-stated");
    // The row stays drawn while a retract is stated, so that it can be cleared, whatever the cycle.
    for c in [CycleChoice::Drill, CycleChoice::Deep] {
        h.state_mut().state.op_ui.params = {
            let mut p = h.state().state.op_ui.params.clone();
            if let OpParams::Drill { chip_break, .. } = &mut p {
                chip_break.retract = Some(0.2);
            }
            p
        };
        set_cycle(&mut h, c);
        assert_eq!(control(&h), Some(false), "{c:?}, stated: it can still be cleared");
        flip(&mut h);
        assert_eq!(retract(&h), None, "{c:?}: none is kept");
        assert!(control(&h).is_none(), "{c:?}: cleared, the row goes");
    }
}

/// What each of the two states means for the program is the row's hover text.
#[test]
fn the_row_says_what_the_two_states_mean() {
    let _g = snapshot_guard();
    assert!(TIP.contains("Set by the control: the hole is posted as the control's own chip-break cycle") && TIP.contains("posted as plain moves"), "{TIP}");
    let mut h = page();
    set_cycle(&mut h, CycleChoice::Peck);
    for stated in [false, true] {
        if stated {
            flip(&mut h);
        }
        assert!(h.query_by_label_contains(TIP).is_none(), "stated {stated}: no text before the pointer is on the row");
        h.get_by_role_and_label(Role::Label, LABEL).hover();
        h.run_steps(90);
        assert!(h.query_by_label_contains(TIP).is_some(), "stated {stated}: the row's hover text; {:?}", structural::painted(&h));
        h.remove_cursor();
        h.run_steps(30);
    }
}

/// The fact line of the folded card says a stated retract, in the row's words. In the narrowest
/// pane neither that line nor a text of the row is cut, once the values are applied (before that the
/// line begins with "1 not applied").
#[test]
fn the_folded_card_says_a_stated_retract_and_nothing_is_cut_at_the_compact_width() {
    let _g = snapshot_guard();
    let kind = camcraft_app::operation::OpType::Drill;
    let long = "Cycle Auto: from the tool and each hole's depth";
    for size in [Vec2::new(1280.0, 1100.0), Vec2::new(730.0, 1100.0)] {
        for (cycle, stated, want) in [
            (CycleChoice::Peck, None, "Cycle Peck"),
            (CycleChoice::Peck, Some(12.345), "Cycle Peck \u{b7} chip-break retract 12.345"),
            (CycleChoice::Auto, None, long),
            (CycleChoice::Auto, Some(12.345), "Cycle Auto \u{b7} chip-break retract 12.345"),
        ] {
            let at = format!("{size:?}, {cycle:?} {stated:?}");
            let mut h = page_at(size);
            if let OpParams::Drill { chip_break, .. } = &mut h.state_mut().state.op_ui.params {
                chip_break.retract = stated;
            }
            set_cycle(&mut h, cycle);
            let row = [LABEL.to_owned(), TOGGLE.to_owned(), format!("{TOGGLE} \u{b7} {DERIVED}")];
            let texts = structural::painted(&h);
            assert!(texts.iter().any(|(t, _)| *t == row[0]) && texts.iter().any(|(t, _)| *t == row[1 + usize::from(stated.is_none())]), "{at}: {texts:?}");
            let gone = cut(&h);
            assert!(!gone.iter().any(|t| row.contains(t)), "{at}: a text of the row is cut: {gone:?}");
            h.state_mut().state.apply_operation_params("Drill");
            h.state_mut().state.op_groups.set_open(kind, SEC_PASSES, false);
            h.run_steps(3);
            let texts = structural::painted(&h);
            assert!(texts.iter().any(|(t, _)| t == want), "{at}: the folded card says {want:?}: {texts:?}");
            if size.x > 1000.0 && stated.is_some() && matches!(cycle, CycleChoice::Peck) {
                shot(&mut h, "peck-retract-stated-folded");
            }
            // `main`'s long line is cut here: the measure sees a cut line.
            assert_eq!(cut(&h).iter().any(|t| t == want), want == long, "{at}: {:?}", cut(&h));
        }
    }
}

/// Auto can drill a hole in one plunge right before a pecked one on its axis; with a stated
/// retract that hole makes no dwell and the generator refuses the operation. While a dwell is
/// stated the row has a short mark, and the text is its hover text and the row's.
#[test]
fn a_dwell_beside_a_stated_retract_marks_the_row_and_the_text_is_hover_text() {
    let _g = snapshot_guard();
    let text = AXIS_HINT;
    assert!(text.contains("on the same axis") && text.contains("no dwell") && text.contains("set the dwell to 0") && text.contains("clear the chip-break retract") && text.contains("an operation of its own"), "{text}");
    let mut h = page();
    let says = |h: &Harness<'static, ShellUi>| h.query_by_label_contains(text).is_some();
    for (cycle, seconds, stated, want) in [
        (CycleChoice::Auto, 0.5, None, false),
        (CycleChoice::Peck, 0.5, Some(0.2), false),
        (CycleChoice::Auto, 0.0, Some(0.2), false),
        (CycleChoice::Auto, 0.5, Some(0.2), true),
    ] {
        let at = format!("{cycle:?}, dwell {seconds}, retract {stated:?}");
        if let OpParams::Drill { dwell, chip_break, .. } = &mut h.state_mut().state.op_ui.params {
            (*dwell, chip_break.retract) = (seconds, stated);
        }
        set_cycle(&mut h, cycle);
        assert!(!says(&h), "{at}: no text on the page");
        let marks = h.query_all_by_role_and_label(Role::Label, MARK).count();
        assert_eq!(marks, usize::from(want), "{at}: {:?}", structural::painted(&h));
        // The row's hover text has it with a retract stated and Auto, the mark's wherever it stands.
        for part in [LABEL, MARK].iter().take(1 + marks) {
            h.get_by_role_and_label(Role::Label, part).hover();
            h.run_steps(90);
            assert_eq!(says(&h), stated.is_some() && matches!(cycle, CycleChoice::Auto), "{at}: the hover text of {part}");
            h.remove_cursor();
            h.run_steps(30);
        }
    }
    let texts = structural::painted(&h);
    let (row, mark) = (structural::at(&texts, LABEL), structural::at(&texts, MARK));
    assert!((row.y - mark.y).abs() < 12.0 && mark.x > row.x, "the mark is in the row: {row:?} {mark:?}");
    assert!(cut(&h).iter().all(|t| t != LABEL && t != TOGGLE), "{:?}", cut(&h));
    shot(&mut h, "auto-retract-stated-dwell");
}

/// The reason itself is in the Issues card: the generator's refusal, with the hole and the ways out.
#[test]
fn the_issues_card_has_the_reason_when_such_a_hole_would_lose_its_dwell() {
    let _g = snapshot_guard();
    let mut h = page();
    let st = &mut h.state_mut().state;
    if let OpParams::Drill { holes, dwell, chip_break, cycle, bottom_z, .. } = &mut st.op_ui.params {
        *holes = [2.0, 9.0]
            .map(|d| camcraft_app::drilling::Hole { xy: camcraft_app::geo2d::Point2::new(0.0, 0.0), radius: 2.0, entry_z: 30.0, floor_z: 30.0 - d, through: false, stepped: false })
            .to_vec();
        (*dwell, chip_break.retract, *cycle, *bottom_z) = (0.5, Some(0.2), CycleChoice::Auto, None);
    }
    st.generate_operation("Drill");
    let mut cause = String::new();
    for _ in 0..400 {
        h.run_steps(1);
        let rows = crate::egui_app::issues_card::rows::collect(&h.state().state);
        cause = rows.into_iter().find(|r| r.operation() == Some("Drill")).map(|r| r.cause).unwrap_or_default();
        if cause.contains("failed") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(cause.contains("would lose its dwell at the bottom") && cause.contains("set the dwell to 0"), "{cause:?}; {}", h.state().state.status);
}

/// An inch document: the stated hop is shown in inches (the 1 mm seed is 0.0394 in).
#[test]
fn an_inch_document_shows_the_retract_in_inches() {
    let _g = snapshot_guard();
    let mut h = page();
    h.state_mut().state.run(CommandKind::SetUnits(camcraft_app::units::Unit::Inches));
    h.run_steps(3);
    set_cycle(&mut h, CycleChoice::Peck);
    flip(&mut h);
    assert_eq!(retract(&h), Some(camcraft_app::cl::CHIP_BREAK_DEFAULT_RETRACT), "the stored value stays millimetres");
    let field = h.get_by_role_and_label(Role::SpinButton, LABEL);
    assert_eq!(field.value().as_deref(), Some("0.0394 in"), "the field reads in the document's unit");
    shot(&mut h, "peck-retract-stated-inch");
}
