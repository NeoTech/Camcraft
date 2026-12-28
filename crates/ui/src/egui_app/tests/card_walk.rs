//! The card layout on every page of the Properties pane: each kind of operation with every
//! group and every "Advanced" part open, and the pages of a tool and a model. No row cuts a word, no two words
//! overlap, and each field has a name, at 1366 points and in the narrowest pane, in both
//! densities, in millimetres and in inches, dark and light.
//! Gate map: covers ui::egui_app::layout::card, card_parts, card_facts, auto_row, form,
//! op_page::groups and the pages that draw a card.
//! Provenance: our own layout law over the painted shapes and the AccessKit tree.

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use camcraft_app::operation::KindInfo;
use camcraft_app::schema::ThemeRef;
use camcraft_app::units::Unit;

use super::*;
use crate::state::{CommandKind, UiTarget};

type H = Harness<'static, ShellUi>;

/// The dock clips its pane this far past the rect of the pane.
const SLACK: f32 = 2.5;

/// One painted text: the words, where they stand, their clip and whether they are cut.
pub(super) struct Text {
    pub words: String,
    pub at: egui::Rect,
    clip: egui::Rect,
    cut: bool,
}

pub(super) fn texts<S>(h: &Harness<'static, S>) -> Vec<Text> {
    fn take(shape: &egui::Shape, clip: egui::Rect, out: &mut Vec<Text>) {
        match shape {
            egui::Shape::Text(t) if !t.galley.text().trim().is_empty() => {
                out.push(Text { words: t.galley.text().to_owned(), at: t.visual_bounding_rect(), clip, cut: t.galley.elided });
            }
            egui::Shape::Vec(v) => v.iter().for_each(|s| take(s, clip, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for s in &h.output().shapes {
        take(&s.shape, s.clip_rect, &mut out);
    }
    out
}

/// What is wrong with the pane as it is drawn now, and how many texts and fields it has.
fn faults(h: &H) -> (Vec<String>, usize, usize) {
    let pane = h.get_by_role_and_label(Role::Pane, "Properties");
    let room = pane.rect();
    let mut bad = Vec::new();
    let mine: Vec<Text> = texts(h).into_iter().filter(|t| room.expand(SLACK).contains(t.at.left_center()) && t.clip.intersects(t.at)).collect();
    for t in &mine {
        if t.cut {
            bad.push(format!("cut: {:?} {:.0} points wide", t.words, t.at.width()));
        }
        // A table that scrolls sideways shows a part of its next column.
        let scrolls = t.words.parse::<f64>().is_ok() && t.clip.right() < room.right() - 8.0;
        if !scrolls && t.at.right() > t.clip.right() + 1.5 || t.at.right() > room.right() + SLACK {
            bad.push(format!("past the edge: {:?} {:?} in {:?}", t.words, t.at, t.clip));
        }
    }
    for (i, a) in mine.iter().enumerate() {
        for b in mine.iter().skip(i + 1) {
            let both = a.at.intersect(b.at);
            if both.width() > 2.0 && both.height() > 4.0 && (a.words != b.words || a.at.min.distance(b.at.min) > 1.0) {
                bad.push(format!("overlap: {:?} {:?} and {:?} {:?}", a.words, a.at, b.words, b.at));
            }
        }
    }
    // The fields of a page start at one place.
    let rows = crate::egui_app::layout::short_names::probe::rows();
    if let Some((_, first)) = rows.first() {
        bad.extend(rows.iter().filter(|(_, x)| (x - first).abs() > 0.6).map(|(l, x)| format!("the field of {l:?} starts at {x:.0}, others at {first:.0}")));
    }
    let mut fields = 0;
    for n in pane.children_recursive() {
        let node = n.accesskit_node();
        if !matches!(node.role(), Role::SpinButton | Role::ComboBox | Role::TextInput | Role::MultilineTextInput | Role::CheckBox | Role::Slider) || node.bounding_box().is_none() {
            continue;
        }
        fields += 1;
        if node.label().is_none_or(|l| l.trim().is_empty()) {
            bad.push(format!("no name: {:?} at {:?}", node.role(), n.rect()));
        }
    }
    (bad, mine.len(), fields)
}

/// The window of one walk: its width, the density, the unit and the theme.
#[derive(Clone, Copy)]
struct Look {
    width: f32,
    comfortable: bool,
    unit: Unit,
    dark: bool,
}

/// A window that is tall enough to draw every row of a page.
fn window(look: Look) -> H {
    let mut h = Harness::builder().with_size(Vec2::new(look.width, 5200.0)).with_pixels_per_point(1.0).build_ui_state(frame, ShellUi::seeded());
    h.run_steps(3);
    let st = &mut h.state_mut().state;
    st.session_prefs.library.comfortable_rows = look.comfortable;
    st.pending.push_back(CommandKind::SelectTheme(if look.dark { ThemeRef::Dark } else { ThemeRef::Named("light".into()) }));
    st.pending.push_back(CommandKind::SetUnits(look.unit));
    h.run_steps(4);
    h
}

fn show(h: &mut H, target: UiTarget) {
    crate::actions::target(&mut h.state_mut().state, target);
    h.state_mut().state.settle();
    h.run_steps(5);
}

fn walk(look: Look) {
    let _g = snapshot_guard();
    let mut h = window(look);
    let (mut bad, mut pages, mut words, mut fields) = (Vec::<String>::new(), 0, 0, 0);
    let mut look_at = |h: &H, page: &str| {
        let (b, w, f) = faults(h);
        (pages, words, fields) = (pages + 1, words + w, fields + f);
        bad.extend(b.into_iter().map(|b| format!("{page}: {b}")));
    };
    super::super::op_page::advanced::open_all(&h.ctx);
    for (ki, k) in KindInfo::ALL.iter().enumerate() {
        let retyped = crate::operations::retype(&h.state().state.op_ui.params.clone(), ki);
        let kind = retyped.kind();
        h.state_mut().state.op_ui.params = retyped;
        for (sec, _) in super::super::op_page::names_of(kind) {
            h.state_mut().state.op_groups.set_open(kind, sec, true);
        }
        h.run_steps(4);
        // The first view of a kind folds what the pane had no room for.
        for (sec, _) in super::super::op_page::names_of(kind) {
            h.state_mut().state.op_groups.set_open(kind, sec, true);
        }
        h.run_steps(3);
        look_at(&h, k.label);
        if crate::op_groups::plan_b(kind) {
            continue;
        }
        for (sec, name) in super::super::op_tabs::SECTIONS.iter().enumerate() {
            if super::super::op_tabs::has_section(kind, sec) {
                h.state_mut().state.op_tab = sec;
                h.run_steps(3);
                look_at(&h, &format!("{} / {name}", k.label));
            }
        }
    }
    let model = camcraft_app::model::model_entities(&h.state().state.world).first().map(|(n, _)| n.clone());
    let mut targets = vec![("tool", UiTarget::Tool(h.state().state.op_ui.tool.clone()))];
    targets.extend(model.map(|m| ("model", UiTarget::Model(m))));
    for (name, target) in targets {
        show(&mut h, target);
        look_at(&h, name);
    }
    assert!(pages > 60 && words > 2000 && fields > 600, "the walk reached only {pages} pages, {words} texts and {fields} fields");
    bad.sort();
    bad.dedup();
    assert!(bad.is_empty(), "{} faults at {} points:\n{}", bad.len(), look.width, bad.join("\n"));
}

#[test]
fn no_card_cuts_a_word_at_1366_dark_and_compact() {
    walk(Look { width: 1366.0, comfortable: false, unit: Unit::Millimeters, dark: true });
}

#[test]
fn no_card_cuts_a_word_at_1366_light_and_comfortable_in_inches() {
    walk(Look { width: 1366.0, comfortable: true, unit: Unit::Inches, dark: false });
}

#[test]
fn no_card_cuts_a_word_in_the_narrowest_pane_light_and_compact_in_inches() {
    walk(Look { width: 730.0, comfortable: false, unit: Unit::Inches, dark: false });
}

#[test]
fn no_card_cuts_a_word_in_the_narrowest_pane_dark_and_comfortable() {
    walk(Look { width: 730.0, comfortable: true, unit: Unit::Millimeters, dark: true });
}
