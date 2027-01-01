//! The layout law at each width of the pane, and the one place where a row gets a second line.
//! Gate map: covers ui::egui_app::layout (card, kit_row, scroll_gutter).
//! Provenance: our own layout law over the painted shapes and the AccessKit tree.

use super::*;

/// The widths between the three of [`PANES`]: an operation of each form of the page, and the
/// groups of a setup, at each fourth point from the least pane to a wide one.
#[test]
fn a_few_pages_keep_the_law_at_each_width() {
    let _g = snapshot_guard();
    let look = Look { pane: 296.0, comfortable: false, unit: Unit::Millimeters, dark: true, lang: camcraft_i18n::Lang::En };
    let widths = || (0..=65).map(|n| workspace::CARD_MIN_WIDTH + 4.0 * n as f32);
    let ops = ["2D Contour", "2D Pocket", "Face", "Drill", "3D Finish", "Rotary Contour", "Profile Rough"];
    let mut walks: Vec<Box<dyn FnOnce() -> BTreeMap<Fault, Place> + Send>> = Vec::new();
    for label in ops {
        walks.push(Box::new(move || {
            let (mut h, mut seen, mut out) = (window(look, ShellUi::seeded()), Seen::default(), BTreeMap::new());
            crate::egui_app::op_page::advanced::open_all(&h.ctx);
            let ki = KindInfo::ALL.iter().position(|k| k.label == label).unwrap_or_else(|| panic!("no kind {label}"));
            let st = &mut h.state_mut().state;
            st.op_ui.params = crate::operations::retype(&st.op_ui.params.clone(), ki);
            let kind = st.op_ui.params.kind();
            for width in widths() {
                h.state_mut().dock.set_width(&Tab::Properties, width);
                for _ in 0..2 {
                    for (sec, _) in crate::egui_app::op_page::names_of(kind) {
                        h.state_mut().state.op_groups.set_open(kind, sec, true);
                    }
                    h.run_steps(2);
                }
                faults(&h, label, &mut seen, &mut out);
            }
            out
        }));
    }
    for group in HomeGroup::ALL {
        walks.push(Box::new(move || {
            let (mut h, mut seen, mut out) = (window(look, super::super::setup_page_fit::job()), Seen::default(), BTreeMap::new());
            show(&mut h, UiTarget::SetupNode("Setup1".into(), SetupPage::Settings));
            for width in widths() {
                h.state_mut().dock.set_width(&Tab::Properties, width);
                let folds = &mut h.state_mut().state.setup_groups;
                HomeGroup::ALL.iter().for_each(|g| folds.set_open(*g, false));
                folds.set_open(group, true);
                h.run_steps(4);
                faults(&h, &format!("Setup on a vise, {group:?}"), &mut seen, &mut out);
            }
            out
        }));
    }
    let walks: Vec<_> = walks.into_iter().map(|walk| std::thread::Builder::new().stack_size(16 << 20).spawn(walk)).collect();
    assert!(known().iter().all(|f| f.0 == HELP), "the list has help texts only");
    let mut new = BTreeMap::new();
    for walk in walks {
        let out = walk.expect("a thread").join().unwrap_or_else(|e| std::panic::resume_unwind(e));
        // A help text has no width: the other walk judges it. No other fault is on the list.
        new.extend(out.into_iter().filter(|(f, _)| f.0 != HELP).map(|(f, (_, at))| (f, at)));
    }
    assert!(new.is_empty(), "{} faults:\n{}", new.len(), lines(new.iter().map(|(f, at)| (f, at.clone()))));
}

/// While a user drags the edge of the pane, a row goes from one line to two one time, at one
/// width for each way, and stands still in each frame.
#[test]
fn a_row_changes_to_two_lines_one_time() {
    let mut h = super::super::contour_page::contour();
    h.set_size(Vec2::new(1366.0, 1100.0));
    let st = &mut h.state_mut().state;
    st.op_tab = crate::egui_app::op_tabs::SEC_HEIGHTS;
    st.op_groups.show_only(st.op_ui.params.kind(), crate::egui_app::op_tabs::SEC_HEIGHTS);
    h.run_steps(4);
    // Two lines: the list of the first "From" stands under its label.
    let two = |h: &H| {
        let words = texts(h);
        let label = words.iter().find(|t| t.words == "From").unwrap_or_else(|| panic!("no label in {:?}", words.iter().map(|t| &t.words).collect::<Vec<_>>())).at;
        let field = h.query_all_by_role_and_label(Role::ComboBox, "From").next().expect("the list").rect();
        field.top() > label.bottom() - 1.0
    };
    let mut walk = |widths: Vec<u16>| {
        let mut seen: Vec<(u16, bool)> = Vec::new();
        for w in widths {
            h.state_mut().dock.set_width(&Tab::Properties, f32::from(w));
            h.run_steps(2);
            let now = two(&h);
            for frame in 0..2 {
                h.run_steps(1);
                assert_eq!(two(&h), now, "{w} points wide, frame {frame}: the row moves on its own");
            }
            seen.push((w, now));
        }
        seen.windows(2).filter(|p| p[0].1 != p[1].1).map(|p| p[1].0).collect::<Vec<_>>()
    };
    let (out, back) = (walk((160..=300).collect()), walk((160..=300).rev().step_by(4).collect()));
    assert_eq!((out.len(), back.len()), (1, 1), "the changes on the way out {out:?} and back {back:?}");
    // Two lines are longer: where they bring the scroll bar, its room keeps them a little longer.
    assert!(out[0].abs_diff(back[0]) <= 16, "the room of a scroll bar between the two ways at most: {out:?} and {back:?}");
}
