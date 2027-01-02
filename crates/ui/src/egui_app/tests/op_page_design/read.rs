//! Reads the design of an operation page from the AccessKit tree of the
//! window, and edits each control to find the field behind it.
//! Provenance: our own layout law; no vendor material.

use std::collections::{BTreeMap, BTreeSet};

use camcraft_app::operation::OpType;
use egui::accesskit::{Action, ActionData, ActionRequest, NodeId, Role, TreeId};
use egui::Rect;
use egui_kittest::kittest::{NodeT, Queryable};

use super::H;
use crate::egui_app::heights_page::EDITORS_DRAWN;
use crate::egui_app::op_page::{advanced, table::page_of};
use crate::op_draft::Fields;
use crate::state::State;

/// The rows of the Cutting data card that write a feed of the operation per
/// tooth: a second measure of the feed, not a second field for it.
const PER_TOOTH: [&str; 2] = ["Feed per tooth (fz)", "Plunge fz"];

/// One widget of the page.
#[derive(Clone, Debug)]
pub(super) struct Item {
    pub role: Role,
    /// The caption of its row, else its own name.
    pub label: String,
    /// The rectangle of that caption.
    pub caption: Option<Rect>,
    pub rect: Rect,
    /// The fields that an edit of it changes.
    pub fields: BTreeSet<String>,
    /// A fold header of egui, not a section of the kit.
    pub egui_fold: bool,
    at: (NodeId, TreeId),
}

/// One group of the page: its header and what stands in it.
#[derive(Clone, Debug)]
pub(super) struct Group {
    pub title: String,
    pub header: Rect,
    pub items: Vec<Item>,
}

#[derive(Clone, Debug)]
pub(super) struct Design {
    pub kind: OpType,
    pub pane: Rect,
    /// The controls over the first group.
    pub top: Vec<Item>,
    pub groups: Vec<Group>,
    /// The controls of the action bar.
    pub bar: Vec<Item>,
    /// The titles of the old height editors that the page drew.
    pub old_heights: BTreeSet<String>,
}

/// A widget that takes a value.
pub(super) fn is_input(role: Role) -> bool {
    matches!(role, Role::SpinButton | Role::TextInput | Role::MultilineTextInput | Role::ComboBox | Role::Slider | Role::CheckBox | Role::Switch | Role::RadioButton)
}

fn is_text(role: Role) -> bool {
    role == Role::Label
}

/// The widgets under the Properties pane, from the top.
fn items(h: &H) -> (Rect, Vec<Item>) {
    let pane = h.get_by_role_and_label(Role::Pane, "Properties");
    let mut captions = BTreeSet::new();
    let mut out = Vec::new();
    for n in pane.children_recursive() {
        let node = n.accesskit_node();
        let role = node.role();
        let Some(b) = node.bounding_box() else { continue };
        let rect = |b: egui::accesskit::Rect| Rect::from_min_max(egui::pos2(b.x0 as f32, b.y0 as f32), egui::pos2(b.x1 as f32, b.y1 as f32));
        if !(is_input(role) || is_text(role) || matches!(role, Role::Button | Role::Link | Role::Tab | Role::DisclosureTriangle)) || b.width() <= 0.0 {
            continue;
        }
        let row = node.labelled_by().find(|l| l.role() == Role::Label);
        if let Some(l) = &row {
            captions.insert(l.locate().0);
        }
        let caption = row.as_ref().and_then(|l| l.bounding_box()).map(rect);
        let label = match row {
            Some(l) => l.value().or_else(|| l.label()).unwrap_or_default(),
            None if is_text(role) => node.value().or_else(|| node.label()).unwrap_or_default(),
            None => node.label().unwrap_or_default(),
        };
        // A section of the kit says its fold as a state too; the header of
        // egui has a name only.
        let egui_fold = role == Role::DisclosureTriangle && node.toggled().is_none();
        out.push(Item { role, label, caption, rect: rect(b), fields: BTreeSet::new(), egui_fold, at: node.locate() });
    }
    // A check box beside a text ("Entry plunge feed | Auto") is on the row
    // of that text.
    let texts: Vec<Item> = out.iter().filter(|i| is_text(i.role) && !captions.contains(&i.at.0)).cloned().collect();
    for i in out.iter_mut().filter(|i| i.role == Role::CheckBox && i.caption.is_none()) {
        let left = |t: &&Item| t.rect.y_range().contains(i.rect.center().y) && t.rect.right() <= i.rect.left() + 1.0;
        if let Some(t) = texts.iter().filter(left).max_by(|a, b| a.rect.right().total_cmp(&b.rect.right())) {
            i.label = format!("{}: {}", t.label, i.label);
            i.caption = Some(t.rect);
            captions.insert(t.at.0);
        }
    }
    // The caption is a part of its row, not a text of its own.
    out.retain(|i| !captions.contains(&i.at.0) && !(is_text(i.role) && i.label.trim().is_empty()));
    out.sort_by(|a, b| (a.rect.center().y.round(), a.rect.left()).partial_cmp(&(b.rect.center().y.round(), b.rect.left())).expect("finite places"));
    let room = pane.rect();
    (room, out)
}

fn send(h: &mut H, at: (NodeId, TreeId), action: Action, data: Option<ActionData>) {
    h.event(egui::Event::AccessKitActionRequest(ActionRequest { action, target_node: at.0, target_tree: at.1, data }));
    h.run_steps(3);
}

/// Each field of the draft by its path, with its value: the lines of its
/// `Debug` form. A value that has no name (what is in a `Some`, an entry of a
/// list) is `[0]`, `[1]`.
fn leaves(state: &State) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut path: Vec<String> = Vec::new();
    let mut unnamed: Vec<usize> = Vec::new();
    for line in format!("{:#?}", Fields::of_draft(&state.op_ui)).lines().skip(1) {
        let depth = (line.len() - line.trim_start().len()) / 4;
        let text = line.trim().trim_end_matches(',');
        if depth == 0 || text.starts_with(['}', ')', ']']) {
            continue;
        }
        path.truncate(depth - 1);
        unnamed.resize(depth + 1, 0);
        let named = text.split_once(": ").filter(|(name, _)| name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
        let (name, value) = match named {
            Some((name, value)) => (name.to_owned(), value),
            None => {
                unnamed[depth] += 1;
                (format!("[{}]", unnamed[depth] - 1), text)
            }
        };
        path.push(name);
        out.insert(path.join("."), value.to_owned());
    }
    out
}

/// The paths of `now` that differ from `was`, each at the highest place that
/// changed.
fn edits(was: &BTreeMap<String, String>, now: &BTreeMap<String, String>) -> BTreeSet<String> {
    let mut out: BTreeSet<String> = BTreeSet::new();
    let all: BTreeSet<&String> = was.keys().chain(now.keys()).collect();
    for path in all {
        let under = |of: &String| path.strip_prefix(of.as_str()).is_some_and(|rest| rest.starts_with('.'));
        if was.get(path) != now.get(path) && !out.iter().any(under) {
            out.insert(path.clone());
        }
    }
    out.into_iter()
        .map(|p| p.strip_prefix("params.").map_or(p.as_str(), |p| p.strip_prefix("[0].").unwrap_or(p)).to_owned())
        .collect()
}

/// Edit the control `item`, note the fields that change, and put the draft
/// back.
fn probe(h: &mut H, item: &Item) -> BTreeSet<String> {
    let draft = h.state().state.op_ui.clone();
    let was = leaves(&h.state().state);
    let seen = |h: &H| -> Vec<(NodeId, TreeId)> { h.root().children_recursive().map(|n| n.accesskit_node().locate()).collect() };
    match item.role {
        Role::SpinButton | Role::Slider => {
            let now = h.root().children_recursive().find(|n| n.accesskit_node().locate() == item.at).and_then(|n| n.accesskit_node().numeric_value());
            // Two tries: a range can refuse one of them.
            for step in [1.0, -0.5] {
                send(h, item.at, Action::SetValue, Some(ActionData::NumericValue(now.unwrap_or(0.0) + step)));
                if !edits(&was, &leaves(&h.state().state)).is_empty() {
                    break;
                }
            }
        }
        Role::ComboBox => {
            // Each entry until one is a change, from the last: the first is
            // often the one that stands there.
            for n in 0..6 {
                egui::Popup::close_all(&h.ctx);
                h.run_steps(2);
                let before = seen(h);
                send(h, item.at, Action::Click, None);
                let list: Vec<_> = h
                    .root()
                    .children_recursive()
                    .filter(|n| !is_text(n.accesskit_node().role()) && n.accesskit_node().label().is_some_and(|l| !l.is_empty()))
                    .map(|n| n.accesskit_node().locate())
                    .filter(|at| !before.contains(at))
                    .collect();
                let Some(entry) = list.iter().rev().nth(n).copied() else { break };
                send(h, entry, Action::Click, None);
                if !edits(&was, &leaves(&h.state().state)).is_empty() {
                    break;
                }
            }
        }
        Role::TextInput | Role::MultilineTextInput => {
            send(h, item.at, Action::Focus, None);
            h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
            h.run_steps(1);
            h.event(egui::Event::Text("1234".into()));
            h.run_steps(2);
            h.key_press(egui::Key::Tab);
            h.run_steps(3);
        }
        _ => send(h, item.at, Action::Click, None),
    }
    let out = edits(&was, &leaves(&h.state().state));
    egui::Popup::close_all(&h.ctx);
    // A field that keeps the focus would write its value after the draft is back.
    if let Some(id) = h.ctx.memory(|m| m.focused()) {
        h.ctx.memory_mut(|m| m.surrender_focus(id));
    }
    h.run_steps(2);
    h.state_mut().state.op_ui = draft;
    h.run_steps(3);
    out
}

/// Open each fold that stands in a group, so that its rows are read too.
fn open_folds(h: &mut H) {
    advanced::open_all(&h.ctx);
    h.run_steps(2);
    // A fold can hold another one.
    for _ in 0..4 {
        let shut: Vec<_> = h
            .get_by_role_and_label(Role::Pane, "Properties")
            .children_recursive()
            .map(|n| n.accesskit_node())
            .filter(|n| n.role() == Role::DisclosureTriangle && n.data().is_expanded() == Some(false))
            .map(|n| n.locate())
            .collect();
        if shut.is_empty() {
            return;
        }
        for at in shut {
            send(h, at, Action::Click, None);
        }
        // A fold opens over some frames.
        h.run_steps(20);
    }
}

impl Design {
    pub(super) fn read(h: &mut H, kind: OpType) -> Self {
        open_folds(h);
        EDITORS_DRAWN.with(|d| d.borrow_mut().clear());
        h.run_steps(2);
        let old_heights = EDITORS_DRAWN.with(|d| d.borrow().clone());
        let (pane, all) = items(h);
        let names: Vec<&str> = page_of(kind).into_iter().flat_map(|p| p.in_order()).map(|g| g.id.name()).collect();
        let is_header = |i: &Item| i.role == Role::Button && names.contains(&i.label.as_str());
        let bar_top = all.iter().find(|i| i.role == Role::Button && i.label == "Generate").map_or(pane.bottom(), |i| i.rect.top());
        let mut design = Design { kind, pane, top: Vec::new(), groups: Vec::new(), bar: Vec::new(), old_heights };
        for mut item in all {
            if item.rect.bottom() > bar_top {
                // The words over the verbs say the state, not the design.
                if !is_text(item.role) {
                    design.bar.push(item);
                }
            } else if is_header(&item) {
                design.groups.push(Group { title: item.label, header: item.rect, items: Vec::new() });
            } else if let Some(n) = design.groups.len().checked_sub(1) {
                if is_input(item.role) {
                    item.fields = probe(h, &item);
                }
                design.groups[n].items.push(item);
            } else if !is_text(item.role) {
                design.top.push(item);
            }
        }
        design
    }

    /// The old parts that the page still draws: the fold headers of egui and
    /// the old height editors.
    pub(super) fn old_parts(&self) -> BTreeSet<String> {
        let folds = self.groups.iter().flat_map(|g| &g.items).filter(|i| i.egui_fold).map(|i| format!("fold {}", i.label));
        folds.chain(self.old_heights.iter().map(|t| format!("height {t}"))).collect()
    }

    /// The rules that hold on each page, whatever its file says.
    pub(super) fn faults(&self) -> Vec<String> {
        let mut out = Vec::new();
        let titles: Vec<&str> = self.groups.iter().map(|g| g.title.as_str()).collect();
        let table: Vec<&str> = page_of(self.kind).into_iter().flat_map(|p| p.in_order()).map(|g| g.id.name()).collect();
        if titles != table {
            out.push(format!("the groups are {titles:?}, the table says {table:?}"));
        }
        let all = || self.top.iter().chain(self.groups.iter().flat_map(|g| &g.items)).chain(&self.bar);
        if let Some(tab) = all().find(|i| i.role == Role::Tab) {
            out.push(format!("the tab {:?}: the page of tabs is drawn", tab.label));
        }
        let inputs: Vec<&Item> = self.groups.iter().flat_map(|g| &g.items).filter(|i| is_input(i.role)).collect();
        // The switch of a `layout::group` has the name of its group.
        for item in inputs.iter().filter(|i| i.caption.is_none() && !(i.role == Role::CheckBox && i.label.starts_with("Use "))) {
            out.push(format!("{:?} {:?} is on no row of a form: draw it with a row of `layout::form`", item.role, item.label));
        }
        for (n, a) in inputs.iter().enumerate() {
            // The switch of a value and the value can be one field.
            let same_sort = |b: &Item| (a.role == Role::CheckBox) == (b.role == Role::CheckBox) && !PER_TOOTH.contains(&b.label.as_str());
            for b in inputs[n + 1..].iter().filter(|b| !a.fields.is_empty() && a.fields == b.fields && same_sort(b)) {
                out.push(format!("{:?} and {:?} are two controls of one field: {:?}", a.label, b.label, a.fields));
            }
        }
        out
    }
}
