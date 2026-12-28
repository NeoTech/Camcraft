//! Another tool on the open operation page (owner, 23 Dec): the surface
//! speed and the feed per tooth that the operation states stay, and the page
//! says what stayed. The numbers are those that the document will have:
//! `camcraft_app::tool_change`, the function of the command.
//! Provenance: our own page over our own law.

use camcraft_app::cutting::feed_of;
use camcraft_app::cutting_hole::hole_feed;
use camcraft_app::model;
use camcraft_app::operation::OpParams;
use camcraft_app::operation::origins::NumberOrigins;
use camcraft_app::schema::Operation;
use camcraft_app::tools::{Tool, WorkMaterial};

use camcraft_app::tool_change::{Numbers, Typed, on_page};

use super::{Fields, merge, op_of};
use crate::state::{OpUi, State};

/// The page of a draft over the operation as it is now.
pub(super) struct Shown {
    pub(super) fields: Fields,
    pub(super) typed: Typed,
    /// Who gave each number.
    pub(super) marks: NumberOrigins,
    words: Option<String>,
    /// The operation got other numbers beside the page while another tool was tried.
    pub(super) tries_over: bool,
}

/// The words of a tool change, and the numbers they speak of: they stand on
/// the page until one of those numbers is another one.
#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    words: String,
    tool: String,
    spindle_rpm: Option<f64>,
    feed: Option<f64>,
}

/// The words of a change of material on one operation: they stand while the
/// document has that material and those numbers.
pub(crate) struct MaterialWords {
    document: u64,
    material: Option<WorkMaterial>,
    name: String,
    kept: Kept,
}

/// The words on the feeds that the machine held, and on a feed per tooth over
/// the tool's, and what they were read from.
pub(crate) struct HeldFeed {
    document: (u64, u64),
    name: String,
    tool: String,
    spindle_rpm: Option<f64>,
    params: OpParams,
    words: Vec<String>,
}

fn main_feed(p: &OpParams) -> Option<f64> {
    hole_feed(p).or_else(|| feed_of(p))
}

impl State {
    /// What the machine held of the feeds that the tool gives to `op`, the
    /// operation `name` as the page shows it, and a feed per tooth over the one
    /// that the tool states. Read once for each edit.
    pub(crate) fn feed_notes(&mut self, name: &str, op: &Operation) -> Vec<String> {
        let document = (self.history.identity(), self.doc_version);
        let kept = self.op_page.held_feed.as_ref().filter(|h| h.document == document && h.name == name && h.tool == op.tool && h.spindle_rpm == op.spindle_rpm && h.params == op.params);
        if let Some(h) = kept {
            return h.words.clone();
        }
        let words = self.tool_named(&op.tool).map_or_else(Vec::new, |t| {
            use camcraft_app::operation::feed_hold::{above_tool, words};
            words(&self.world, op, &t).into_iter().chain(above_tool(&self.world, op, &t)).collect()
        });
        self.op_page.held_feed = Some(HeldFeed { document, name: name.to_owned(), tool: op.tool.clone(), spindle_rpm: op.spindle_rpm, params: op.params.clone(), words: words.clone() });
        words
    }

    fn tool_named(&self, name: &str) -> Option<Tool> {
        model::find_by_name(&self.world, name).and_then(|e| model::tool_of(&self.world, &e))
    }

    /// What the page of `draft` shows over the operation `op` as it is now: the edits of the
    /// user on the fields of the document, and its numbers worked out anew. `None` where the
    /// draft has no edit, or is for another kind.
    pub(super) fn over_the_document(&self, draft: &OpUi, op: &Operation) -> Option<Shown> {
        let base = draft.base.as_deref()?;
        let (now, mut mine, mut typed) = (Fields::of(op), Fields::of_draft(draft), draft.typed.clone());
        if mine.params.kind() != now.params.kind() || (mine == *base && typed.is_empty()) {
            return None;
        }
        // Somebody else gave the operation other numbers while tools were tried: those stand.
        let tries_over = mine.tool != base.tool && Numbers { params: &base.params, spindle_rpm: base.spindle_rpm, tool: &base.tool }.differ(op);
        if tries_over {
            (mine.tool, typed) = (now.tool.clone(), Default::default());
        }
        let mut fields = if *base == now { mine } else { merge::onto(base, &mine, &now).unwrap_or_else(|| now.clone()) };
        if tries_over {
            fields.tool = now.tool;
        }
        let page = Operation { tool: fields.tool.clone(), params: fields.params.clone(), ..op.clone() };
        let out = on_page(&self.world, op, &typed, &page);
        (fields.params, fields.spindle_rpm) = (out.params, out.spindle_rpm);
        Some(Shown { fields, typed, marks: out.origins, words: out.kept, tries_over })
    }

    pub(super) fn put_on_page(&mut self, shown: Shown) {
        let ui = &mut self.op_ui;
        ui.take_fields(shown.fields);
        (ui.typed, ui.marks) = (shown.typed, shown.marks);
        let (tool, spindle_rpm, feed) = (ui.tool.clone(), ui.own_speed(), main_feed(ui.params()));
        ui.kept = shown.words.map(|words| Kept { words, tool, spindle_rpm, feed });
    }

    /// The numbers of the draft for its tool, its speed and the document of now.
    fn work_out_draft(&mut self) {
        let Some(op) = op_of(self, &self.op_ui.name) else { return };
        match self.over_the_document(&self.op_ui, &op) {
            Some(shown) => self.put_on_page(shown),
            // Back on what the document has.
            None => self.op_ui.kept = None,
        }
    }

    /// Put `tool` in the draft, with the numbers that it brings and those that
    /// the operation keeps.
    pub(crate) fn put_tool_in_draft(&mut self, tool: &str) {
        if self.op_ui.tool != tool {
            self.op_ui.tool = tool.to_owned();
            self.work_out_draft();
        }
    }

    /// What was typed in the numbers `names` is dropped: no field shows them.
    pub(crate) fn take_back(&mut self, names: &[&str]) {
        if self.op_ui.typed.names().any(|typed| names.contains(&typed)) {
            names.iter().for_each(|what| self.op_ui.typed.forget(what));
            self.work_out_draft();
        }
    }

    /// The speed typed on the page, or cleared: the feeds of the draft that
    /// nobody typed follow it, as they will in the document.
    pub(crate) fn put_speed_in_draft(&mut self, rpm: Option<f64>) {
        self.op_ui.speed_by_user(rpm);
        self.work_out_draft();
    }

    /// The words of a change of material, for the pages of its operations.
    pub(crate) fn keep_words(&mut self, kept: Vec<(String, String)>) {
        self.op_page.material_words = kept
            .into_iter()
            .filter_map(|(name, words)| {
                let (op, words) = (op_of(self, &name)?, camcraft_app::tool_change::without_more(&words)?);
                let kept = Kept { words, tool: op.tool.clone(), spindle_rpm: op.spindle_rpm, feed: main_feed(&op.params) };
                Some(MaterialWords { document: self.history.identity(), material: self.material_of(&op), name, kept })
            })
            .collect();
    }

    fn material_of(&self, op: &Operation) -> Option<WorkMaterial> {
        camcraft_app::stock_material::in_force(&self.world, op.setup.as_deref())
    }

    /// What the last change of tool on the open draft, or of its material,
    /// kept, while it holds.
    pub(crate) fn kept_words(&self) -> Option<&str> {
        let ui = &self.op_ui;
        let holds = |k: &Kept| k.tool == ui.tool && k.spindle_rpm == ui.own_speed() && k.feed == main_feed(ui.params());
        let of_tool = ui.kept.as_ref().filter(|k| holds(k));
        let of_material = || {
            let m = self.op_page.material_words.iter().find(|m| m.name == ui.name && m.document == self.history.identity() && holds(&m.kept))?;
            (op_of(self, &ui.name).and_then(|op| self.material_of(&op)) == m.material).then_some(&m.kept)
        };
        of_tool.or_else(of_material).map(|k| k.words.as_str())
    }
}
