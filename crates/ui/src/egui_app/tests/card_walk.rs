//! The layout law of docs/ui/design.md on every page of the Properties pane that draws a card:
//! each kind of operation with every group and every "Advanced" part open, the setup page of
//! each kind of machine, and the pages of a tool and a model. Each is drawn in a wide and in the
//! narrowest pane, in both densities, in millimetres and in inches, dark and light, and in each
//! language that ships; first as it opens, and then with each box on. A page fails by name on a field that does not start at the left edge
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

mod faults;
mod widths;

use faults::faults;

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
    pub ink: egui::Color32,
}

impl Text {
    /// Whether its widget cut it.
    pub fn elided(&self) -> bool {
        self.cut
    }

    /// The part of it that its clip lets through.
    pub fn shown(&self) -> egui::Rect {
        self.at.intersect(self.clip)
    }
}

fn ink(t: &egui::epaint::TextShape) -> egui::Color32 {
    let own = t.galley.job.sections.first().map_or(egui::Color32::PLACEHOLDER, |s| s.format.color);
    t.override_text_color.unwrap_or(if own == egui::Color32::PLACEHOLDER { t.fallback_color } else { own })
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
                out.push(Text { words: t.galley.text().to_owned(), at: t.visual_bounding_rect(), clip, cut: t.galley.elided, broken: broken(&t.galley), ink: ink(t) });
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
const MOST: usize = 1194;

/// One fault: its kind, the page, and the words of the row, the text or the field.
type Fault = (&'static str, String, String);

/// How often a fault stands on its page at most, in each language that has it, and the first place.
type Place = (BTreeMap<&'static str, usize>, String);

/// The page as the list names it: with the number of times where that is not one, for each
/// language where they differ or one has no such fault: "2D Contour x3", "Face [en] x1".
fn token(page: &str, langs: &BTreeMap<&'static str, usize>) -> String {
    let first = langs.values().next().copied().unwrap_or(0);
    if langs.len() == camcraft_i18n::Lang::ALL.len() && langs.values().all(|n| *n == first) {
        return if first == 1 { page.to_owned() } else { format!("{page} x{first}") };
    }
    let each: Vec<String> = langs.iter().map(|(lang, n)| format!("{page} [{lang}] x{n}")).collect();
    each.join("; ")
}

/// The units of a field: in millimetres, and in inches.
type Units = (&'static [&'static str], &'static [&'static str]);
const LENGTH: Units = (&["mm"], &["in"]);
const FEED: Units = (&["mm/min", "mm/rev"], &["in/min", "in/rev"]);
const ANGLE: Units = (&["\u{b0}"], &["\u{b0}"]);

/// The fields that show a unit on each page that has them, and which one.
const WITH_UNIT: [(&str, Units); 15] = [
    ("Stepdown", LENGTH), ("Stepover", LENGTH), ("Stock to leave", LENGTH), ("Floor stock", LENGTH), ("Tab width", LENGTH), ("Tab height", LENGTH),
    ("Lead length", LENGTH), ("Feed", FEED), ("Plunge feed", FEED), ("Max ramp angle", ANGLE), ("Offset", LENGTH), ("Length (X)", LENGTH),
    ("Width (Y)", LENGTH), ("Height (Z)", LENGTH), ("X origin", LENGTH),
];

/// The kinds of fault, as the list names them.
const EDGE: &str = "edge";
const CUT: &str = "cut";
const UNIT: &str = "unit";
const OWN: &str = "own field";
const HELP: &str = "help";
const OVER: &str = "overlap";
const NAME: &str = "name";
const SAME: &str = "same";
const TWICE: &str = "twice";
const KINDS: [&str; 9] = [EDGE, CUT, UNIT, OWN, HELP, OVER, NAME, SAME, TWICE];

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
    with_unit: BTreeSet<(&'static str, bool)>,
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

/// Switch each box of the pane on that is off, and then those that this brought: the rows of the
/// optional parts are on the page. Each box is clicked one time.
fn switch_on(h: &mut H) {
    let mut tried = BTreeSet::new();
    while let Some(id) = {
        let pane = h.get_by_role_and_label(Role::Pane, "Properties");
        pane.children_recursive()
            .filter(|n| matches!(n.accesskit_node().role(), Role::CheckBox) && n.accesskit_node().bounding_box().is_some() && !n.accesskit_node().is_disabled())
            .find(|n| n.accesskit_node().toggled() == Some(egui::accesskit::Toggled::False) && !tried.contains(&format!("{:?}", n.accesskit_node().id())))
            .map(|n| {
                n.click_accesskit();
                format!("{:?}", n.accesskit_node().id())
            })
    } {
        tried.insert(id);
        h.run_steps(2);
    }
    h.run_steps(2);
}

/// Each kind of operation, then a tool and a model.
fn operations(look: Look, seen: &mut Seen, out: &mut BTreeMap<Fault, Place>) {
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
            switch_on(&mut h);
            faults(&h, k.label, seen, out);
            continue;
        }
        for (sec, name) in super::super::op_tabs::SECTIONS.iter().enumerate() {
            if super::super::op_tabs::has_section(kind, sec) {
                h.state_mut().state.op_tab = sec;
                h.run_steps(3);
                faults(&h, &format!("{}, {name}", k.label), seen, out);
                switch_on(&mut h);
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
fn setups(look: Look, seen: &mut Seen, out: &mut BTreeMap<Fault, Place>) {
    let groups = |h: &mut H, what: &str, seen: &mut Seen, out: &mut BTreeMap<Fault, Place>| {
        h.state_mut().state.setup_groups.all_more = true;
        show(h, UiTarget::SetupNode("Setup1".into(), SetupPage::Settings));
        for group in HomeGroup::ALL {
            let folds = &mut h.state_mut().state.setup_groups;
            HomeGroup::ALL.iter().for_each(|g| folds.set_open(*g, false));
            folds.set_open(group, true);
            h.run_steps(5);
            faults(h, &format!("Setup on {what}, {group:?}"), seen, out);
            switch_on(h);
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
                out.values_mut().for_each(|v| v.1 = format!("{at}: {}", v.1));
                (look, ops, seen, out)
            })
        })
        .collect();
    let mut all = BTreeMap::<Fault, Place>::new();
    let mut with_unit = BTreeSet::new();
    for walk in walks {
        let (look, ops, seen, out) = walk.expect("a thread").join().unwrap_or_else(|e| std::panic::resume_unwind(e));
        let (pages, words, fields, rows) = if ops { (60, 2000, 600, 600) } else { (40, 400, 100, 100) };
        assert!(seen.pages >= pages && seen.words > words && seen.fields > fields && seen.rows > rows, "the walk reached only {} pages, {} texts, {} fields and {} rows at {}", seen.pages, seen.words, seen.fields, seen.rows, look.pane);
        for (fault, (langs, at)) in out {
            let place = all.entry(fault).or_insert_with(|| (BTreeMap::new(), at));
            for (lang, n) in langs {
                let most = place.0.entry(lang).or_default();
                *most = n.max(*most);
            }
        }
        with_unit.extend(seen.with_unit);
    }
    assert_eq!(with_unit.len(), 2 * WITH_UNIT.len(), "the walk reads the unit of {with_unit:?} only");
    let found: BTreeMap<Fault, String> = all.iter().flat_map(|((kind, page, words), (langs, at))| token(page, langs).split("; ").map(|p| ((*kind, p.to_owned(), words.clone()), at.clone())).collect::<Vec<_>>()).collect();
    let known = known();
    let new = lines(found.iter().filter(|(f, _)| !known.contains(*f)).map(|(f, at)| (f, at.clone())));
    let gone = lines(known.iter().filter(|f| !found.contains_key(*f)).map(|f| (f, "is good now: take it out of the list".into())));
    assert!(new.is_empty(), "{} faults, {} known. New ones:\n{new}\nGood now:\n{gone}", found.len(), known.len());
    assert!(gone.is_empty(), "the list has faults that are gone:\n{gone}");
    assert!(known.len() <= MOST, "the list has {} faults and may have {MOST}: a new page obeys the law", known.len());
    assert_eq!(known.len(), MOST, "the list got shorter: put the number down too");
}
