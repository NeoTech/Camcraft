//! The layout law of docs/ui/design.md on every page of the Properties pane that draws a card:
//! each kind of operation with every group and every "Advanced" part open, the setup page of
//! each kind of machine, and the pages of a tool and a model. Each is drawn in a wide and in the
//! narrowest pane, in both densities, in millimetres and in inches, dark and light, and in each
//! language that ships. A page fails by name on a field that does not start at the left edge
//! of its page, a word that is cut, a unit outside its field, a field that is not the shared one,
//! two texts with the same short form, and a row without a help text; and on two texts over each other and a field without a name.
//! What is wrong today stands in `card_walk_known.txt`, with its reason. That list gets shorter only.
//! Gate map: covers ui::egui_app::layout::card, card_parts, card_facts, auto_row, form, kit_row,
//! op_page::groups, setup_home and the pages that draw a card.
//! Provenance: our own layout law over the painted shapes and the AccessKit tree.

use std::collections::{BTreeMap, BTreeSet};

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use camcraft_app::machine_modes::MACHINE_MODES;
use camcraft_app::operation::KindInfo;
use camcraft_app::schema::ThemeRef;
use camcraft_app::units::Unit;

use super::*;
use crate::egui_app::layout::short_names::probe;
use crate::setup_groups::HomeGroup;
use crate::state::{CommandKind, SetupPage, UiTarget};

mod widths;

type H = Harness<'static, ShellUi>;

/// The dock clips its pane this far past the rect of the pane.
const SLACK: f32 = 2.5;

/// One painted text: the words, where they stand, their clip and whether they are cut.
pub(super) struct Text {
    pub words: String,
    pub at: egui::Rect,
    clip: egui::Rect,
    cut: bool,
    /// A line of it ends inside a word.
    broken: bool,
}

/// Whether a line of `galley` ends inside a word.
fn broken(galley: &egui::Galley) -> bool {
    let lines: Vec<String> = galley.rows.iter().map(|r| r.text()).collect();
    lines.windows(2).any(|l| {
        let (end, start) = (l[0].chars().next_back(), l[1].chars().next());
        end.zip(start).is_some_and(|(a, b)| a.is_alphanumeric() && (b.is_alphanumeric() || b == '\u{2026}'))
    })
}

pub(super) fn texts<S>(h: &Harness<'static, S>) -> Vec<Text> {
    fn take(shape: &egui::Shape, clip: egui::Rect, out: &mut Vec<Text>) {
        match shape {
            egui::Shape::Text(t) if !t.galley.text().trim().is_empty() => {
                out.push(Text { words: t.galley.text().to_owned(), at: t.visual_bounding_rect(), clip, cut: t.galley.elided, broken: broken(&t.galley) });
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

/// The list of today, and how many faults it may have: a number that only goes down.
const KNOWN: &str = include_str!("card_walk_known.txt");
const MOST: usize = 1007;

/// One fault: its kind, the page, and the words of the row, the text or the field.
type Fault = (&'static str, String, String);

/// The kinds of fault, as the list names them.
const EDGE: &str = "edge";
const CUT: &str = "cut";
const UNIT: &str = "unit";
const OWN: &str = "own field";
const HELP: &str = "help";
const OVER: &str = "overlap";
const NAME: &str = "name";
const SAME: &str = "same";
const KINDS: [&str; 8] = [EDGE, CUT, UNIT, OWN, HELP, OVER, NAME, SAME];

/// The units that a field writes after its number.
const UNITS: [&str; 18] = ["mm", "in", "rpm", "mm/min", "in/min", "mm/rev", "in/rev", "m/min", "SFM", "\u{b0}", "deg", "%", "s", "ms", "kg", "kW", "mm/tooth", "in/tooth"];

/// Whether a label ends with a unit in brackets: "Depth (mm)".
fn names_a_unit(label: &str) -> bool {
    label.trim_end().strip_suffix(')').and_then(|l| l.rsplit_once('(')).is_some_and(|(_, u)| UNITS.contains(&u.trim()))
}

/// What a page has on it: the walk must not pass on an empty one.
#[derive(Default)]
struct Seen {
    pages: usize,
    words: usize,
    fields: usize,
    rows: usize,
}

/// What is wrong with the pane as it is drawn now.
fn faults(h: &H, page: &str, seen: &mut Seen, out: &mut BTreeMap<Fault, String>) {
    let pane = h.get_by_role_and_label(Role::Pane, "Properties");
    let room = pane.rect();
    let mut bad = |kind: &'static str, words: &str, at: String| {
        out.entry((kind, page.to_owned(), words.replace(['|', ';', '\n'], " "))).or_insert(at);
    };
    let drawn = probe::drawn();
    let inputs: Vec<(Role, String, egui::Rect)> = pane
        .children_recursive()
        .filter(|n| matches!(n.accesskit_node().role(), Role::SpinButton | Role::ComboBox | Role::TextInput | Role::MultilineTextInput | Role::CheckBox | Role::Slider))
        .filter(|n| n.accesskit_node().bounding_box().is_some())
        .map(|n| (n.accesskit_node().role(), n.accesskit_node().label().unwrap_or_default(), n.rect()))
        .collect();
    let mine: Vec<Text> = texts(h).into_iter().filter(|t| room.expand(SLACK).contains(t.at.center()) && t.clip.intersects(t.at)).collect();
    // The one button that changes the unit of its field has that unit for its name.
    let changes_the_unit = |at: egui::Pos2| drawn.rows.iter().any(|r| r.label == "Spindle speed" && r.control.contains(at));
    for t in &mine {
        // A table that scrolls sideways shows a part of its next column.
        let scrolls = t.words.parse::<f64>().is_ok() && t.clip.right() < room.right() - 8.0;
        if t.cut || t.broken || !scrolls && t.at.right() > t.clip.right() + 1.5 || t.at.right() > room.right() + SLACK || t.at.bottom() > t.clip.bottom() + SLACK {
            bad(CUT, &t.words, format!("{:?} in {:?}", t.at, t.clip));
        }
        // A list that shows no word of its name says nothing.
        if t.words.trim() == "\u{2026}" && inputs.iter().any(|(_, _, r)| r.contains(t.at.center())) {
            bad(CUT, "a list shows no word", format!("{:?}", t.at));
        }
        let in_a_field = inputs.iter().any(|(role, _, r)| *role != Role::CheckBox && r.contains(t.at.center()));
        if UNITS.contains(&t.words.trim()) && !in_a_field && !changes_the_unit(t.at.center()) {
            bad(UNIT, &t.words, format!("{:?}", t.at));
        }
    }
    for t in mine.iter().filter(|t| t.words.starts_with("  ")) {
        if !inputs.iter().any(|(_, _, r)| r.contains(t.at.center())) {
            bad(EDGE, t.words.trim(), format!("{:?} starts with spaces", t.at));
        }
    }
    for (i, a) in mine.iter().enumerate() {
        for b in mine.iter().skip(i + 1) {
            let both = a.at.intersect(b.at);
            if both.width() > 2.0 && both.height() > 4.0 && (a.words != b.words || a.at.min.distance(b.at.min) > 1.0) {
                bad(OVER, &format!("{} / {}", a.words, b.words), format!("{:?} and {:?}", a.at, b.at));
            }
        }
    }
    // Two texts of one page never have the same short form.
    let mut forms = BTreeMap::<&str, BTreeSet<&str>>::new();
    for (whole, shown) in &drawn.forms {
        forms.entry(shown).or_default().insert(whole);
    }
    // A header with no room for a fact beside its title has "..." or nothing there: no name to mix up.
    for (shown, whole) in forms.iter().filter(|(shown, whole)| whole.len() > 1 && !matches!(shown.trim(), "" | "\u{2026}")) {
        bad(SAME, shown, format!("{whole:?}"));
    }
    // Most rows give the edge of the page; the others are named.
    let edge = |r: &probe::Row| (r.control.left() * 2.0).round() as i64;
    let mut edges = BTreeMap::<i64, usize>::new();
    for r in &drawn.rows {
        *edges.entry(edge(r)).or_default() += 1;
    }
    let first = edges.iter().max_by_key(|(_, n)| **n).map_or(0, |(x, _)| *x);
    for r in &drawn.rows {
        if (edge(r) - first).abs() > 1 {
            bad(EDGE, &r.label, format!("starts at {:.0}, the others at {:.0}", r.control.left(), first as f32 / 2.0));
        }
        // The field itself starts where its row gives it the place.
        let inside = inputs.iter().filter(|(_, _, at)| r.control.expand(1.0).contains(at.center())).map(|(_, _, at)| at.left()).fold(f32::INFINITY, f32::min);
        if inside.is_finite() && (inside - r.control.left()).abs() > 0.6 {
            bad(EDGE, &r.label, format!("the field starts at {inside:.1}, its row gives {:.1}", r.control.left()));
        }
        if names_a_unit(&r.label) {
            bad(UNIT, &r.label, "the unit is in the label".into());
        }
        if !r.help && !r.label.is_empty() {
            bad(HELP, &r.label, String::new());
        }
    }
    for n in pane.children_recursive().filter(|n| n.accesskit_node().role() == Role::Button && n.accesskit_node().bounding_box().is_some()) {
        if n.rect().right() > room.right() + SLACK || n.rect().left() < room.left() - SLACK {
            bad(CUT, &format!("button {}", n.accesskit_node().label().unwrap_or_default()), format!("{:?} in {room:?}", n.rect()));
        }
    }
    for (role, label, at) in &inputs {
        if label.trim().is_empty() {
            bad(NAME, &format!("{role:?}"), format!("{at:?}"));
        }
        // A field stands in a row, and is the shared number, list or text field.
        let row = drawn.rows.iter().any(|r| r.control.expand(1.0).contains(at.center()));
        let shared = matches!(role, Role::CheckBox | Role::Slider) || drawn.fields.iter().any(|f| f.expand(1.0).contains(at.center()));
        if !row || !shared {
            bad(OWN, &format!("{role:?} {label}"), format!("{} {at:?}", if row { "not the shared field" } else { "in no row" }));
        }
    }
    seen.pages += 1;
    seen.words += mine.len();
    seen.fields += inputs.len();
    seen.rows += drawn.rows.len();
}

/// The widths of the pane, in points: a new one, a narrow one where
/// a label gets its own line, and the least that a user can drag it to, in its column and as a card
/// of its own (the workspace has one bound for both).
const PANES: [f32; 3] = [296.0, 226.0, workspace::CARD_MIN_WIDTH];

/// One walk: the width of the pane, the density, the unit, the theme and the language.
#[derive(Clone, Copy)]
struct Look {
    pane: f32,
    comfortable: bool,
    unit: Unit,
    dark: bool,
    lang: camcraft_i18n::Lang,
}

/// A window on `sh` that is tall enough to draw every row of a page.
fn window(look: Look, sh: ShellUi) -> H {
    camcraft_i18n::set_lang(look.lang);
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 5600.0)).with_pixels_per_point(1.0).build_ui_state(frame, sh);
    h.run_steps(3);
    let st = &mut h.state_mut().state;
    st.session_prefs.library.comfortable_rows = look.comfortable;
    st.pending.push_back(CommandKind::SelectTheme(if look.dark { ThemeRef::Dark } else { ThemeRef::Named("light".into()) }));
    st.pending.push_back(CommandKind::SetUnits(look.unit));
    h.state_mut().dock.set_width(&Tab::Properties, look.pane);
    h.run_steps(4);
    let drawn = h.get_by_role_and_label(Role::Pane, "Properties").rect().width();
    // The card keeps 6 points at each side.
    assert!((drawn - (look.pane - 12.0)).abs() < 2.0, "the pane is {drawn} wide in a card of {}", look.pane);
    h
}

fn show(h: &mut H, target: UiTarget) {
    crate::actions::target(&mut h.state_mut().state, target);
    h.state_mut().state.settle();
    h.run_steps(5);
}

/// Each kind of operation, then a tool and a model.
fn operations(look: Look, seen: &mut Seen, out: &mut BTreeMap<Fault, String>) {
    let mut h = window(look, ShellUi::seeded());
    super::super::op_page::advanced::open_all(&h.ctx);
    for (ki, k) in KindInfo::ALL.iter().enumerate() {
        let retyped = crate::operations::retype(&h.state().state.op_ui.params.clone(), ki);
        let kind = retyped.kind();
        h.state_mut().state.op_ui.params = retyped;
        // The first view of a kind folds what the pane had no room for.
        for _ in 0..2 {
            for (sec, _) in super::super::op_page::names_of(kind) {
                h.state_mut().state.op_groups.set_open(kind, sec, true);
            }
            h.run_steps(4);
        }
        faults(&h, k.label, seen, out);
        if crate::op_groups::plan_b(kind) {
            continue;
        }
        for (sec, name) in super::super::op_tabs::SECTIONS.iter().enumerate() {
            if super::super::op_tabs::has_section(kind, sec) {
                h.state_mut().state.op_tab = sec;
                h.run_steps(3);
                faults(&h, &format!("{}, {name}", k.label), seen, out);
            }
        }
    }
    let model = camcraft_app::model::model_entities(&h.state().state.world).first().map(|(n, _)| n.clone());
    let tool = h.state().state.op_ui.tool.clone();
    show(&mut h, UiTarget::Tool(tool));
    faults(&h, "Tool", seen, out);
    show(&mut h, UiTarget::Model(model.expect("the seed has a model")));
    faults(&h, "Model", seen, out);
}

/// Each group of the setup page with its "Advanced" part: a job in a vise, then a setup on the
/// machine of each mode.
fn setups(look: Look, seen: &mut Seen, out: &mut BTreeMap<Fault, String>) {
    let groups = |h: &mut H, what: &str, seen: &mut Seen, out: &mut BTreeMap<Fault, String>| {
        h.state_mut().state.setup_groups.all_more = true;
        show(h, UiTarget::SetupNode("Setup1".into(), SetupPage::Settings));
        for group in HomeGroup::ALL {
            let folds = &mut h.state_mut().state.setup_groups;
            HomeGroup::ALL.iter().for_each(|g| folds.set_open(*g, false));
            folds.set_open(group, true);
            h.run_steps(5);
            faults(h, &format!("Setup on {what}, {group:?}"), seen, out);
        }
    };
    let mut h = window(look, super::setup_page_fit::job());
    groups(&mut h, "a vise", seen, out);
    for (_, caption, machine) in MACHINE_MODES {
        let mut h = window(look, ShellUi::fresh());
        let st = &mut h.state_mut().state;
        st.run(CommandKind::LoadBuiltinMachine(machine.into()));
        let bar = camcraft_app::stock::StockShape::Cylinder { diameter: 53.5, height: 80.0 };
        let block = camcraft_app::stock::StockShape::Box { dx: 64.0, dy: 53.5, dz: 29.0 };
        let shape = if caption.starts_with("Turning") || caption.starts_with("Mill-") { bar } else { block };
        st.run(CommandKind::SetStockPose { shape, pos: [0.0; 3], rot: [0.0, 0.0, 0.0, 1.0] });
        assert_eq!(camcraft_app::setup::active(&st.world).as_deref(), Some("Setup1"), "{caption}: {}", *st.status);
        groups(&mut h, caption, seen, out);
    }
}

/// The looks of one walk: each pane with each unit, and the other choices in turn.
fn looks() -> Vec<Look> {
    let (mm, inch) = (Unit::Millimeters, Unit::Inches);
    let mut all = Vec::new();
    for lang in camcraft_i18n::Lang::ALL {
        let base = PANES.into_iter().flat_map(|pane| [(pane, mm), (pane, inch)]);
        for (k, (pane, unit)) in base.enumerate() {
            all.push(Look { pane, comfortable: k % 2 == 1, unit, dark: k % 4 < 2, lang });
        }
    }
    all
}

/// The list of today: a line is `kind | words | page; page | reason`.
fn known() -> BTreeSet<Fault> {
    let mut out = BTreeSet::new();
    for (n, line) in KNOWN.lines().enumerate().filter(|(_, l)| !l.trim().is_empty() && !l.starts_with('#')) {
        let parts: Vec<&str> = line.split(" | ").collect();
        let [kind, words, pages, reason] = parts[..] else { panic!("line {}: {line:?}", n + 1) };
        let kind = KINDS.into_iter().find(|k| *k == kind).unwrap_or_else(|| panic!("line {}: no kind {kind:?}", n + 1));
        assert!(!reason.trim().is_empty(), "line {}: no reason", n + 1);
        for page in pages.split("; ") {
            assert!(out.insert((kind, page.to_owned(), words.to_owned())), "line {}: {page:?} twice", n + 1);
        }
    }
    out
}

/// The faults as lines of the list, with the first place of each.
fn lines<'a>(faults: impl Iterator<Item = (&'a Fault, String)>) -> String {
    let mut rows = BTreeMap::<(&str, &str), (Vec<&str>, String)>::new();
    for ((kind, page, words), at) in faults {
        rows.entry((kind, words)).or_insert_with(|| (Vec::new(), at)).0.push(page);
    }
    rows.into_iter().map(|((kind, words), (pages, at))| format!("WALK {kind} | {words} | {} | {at}\n", pages.join("; "))).collect()
}

#[test]
fn every_card_keeps_the_layout_law() {
    let _g = snapshot_guard();
    let walks: Vec<_> = looks()
        .into_iter()
        .flat_map(|look| [(look, true), (look, false)])
        .map(|(look, ops)| {
            std::thread::Builder::new().stack_size(16 << 20).spawn(move || {
                let (mut seen, mut out) = (Seen::default(), BTreeMap::new());
                if ops { operations(look, &mut seen, &mut out) } else { setups(look, &mut seen, &mut out) }
                let at = format!("{:.0} points, {:?}, {}", look.pane, look.unit, look.lang.tag());
                out.values_mut().for_each(|v| *v = format!("{at}: {v}"));
                (look, ops, seen, out)
            })
        })
        .collect();
    let mut found = BTreeMap::new();
    for walk in walks {
        let (look, ops, seen, out) = walk.expect("a thread").join().unwrap_or_else(|e| std::panic::resume_unwind(e));
        let (pages, words, fields, rows) = if ops { (60, 2000, 600, 600) } else { (40, 400, 100, 100) };
        assert!(seen.pages >= pages && seen.words > words && seen.fields > fields && seen.rows > rows, "the walk reached only {} pages, {} texts, {} fields and {} rows at {}", seen.pages, seen.words, seen.fields, seen.rows, look.pane);
        for (fault, at) in out {
            found.entry(fault).or_insert(at);
        }
    }
    let known = known();
    let new = lines(found.iter().filter(|(f, _)| !known.contains(*f)).map(|(f, at)| (f, at.clone())));
    let gone = lines(known.iter().filter(|f| !found.contains_key(*f)).map(|f| (f, "is good now: take it out of the list".into())));
    assert!(new.is_empty(), "{} faults, {} known. New ones:\n{new}\nGood now:\n{gone}", found.len(), known.len());
    assert!(gone.is_empty(), "the list has faults that are gone:\n{gone}");
    assert!(known.len() <= MOST, "the list has {} faults and may have {MOST}: a new page obeys the law", known.len());
    assert_eq!(known.len(), MOST, "the list got shorter: put the number down too");
}
