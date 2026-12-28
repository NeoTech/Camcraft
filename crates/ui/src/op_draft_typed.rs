//! Who gave the numbers of the open operation page. The parameters and the speed of the
//! draft are read by everybody and written here alone: by [`OpUi::by_user`] and the two
//! setters beside it, which mark each number that they write as typed, and by
//! [`OpUi::take_fields`], for what the page worked out from the document. There is no other
//! way to write them, so a new field cannot forget it.
//! Provenance: our own page law.

use std::ops::{Deref, DerefMut};

use camcraft_app::operation::OpParams;
use camcraft_app::operation::origins::{NumberOrigins, differing, name_at, set_feed};
use camcraft_app::schema::Operation;
use camcraft_app::tool_change::{Numbers, Typed};

use super::Fields;
use super::merge::changed_paths;
use super::names::{self, Mark};
use crate::state::OpUi;

/// The name of the operation's own speed in the project file.
const SPEED: &str = "speed";

pub use value::ReadOnly;
use value::{read, write};

/// A value as the document has it, or as a new operation starts.
pub(crate) fn of_document<T>(v: T) -> ReadOnly<T> {
    value::new(v)
}

/// The parameters of the draft while the user edits them. Each number that he changed, or
/// that a field took from him ([`Typing::took`]), is typed when this goes away.
pub struct Typing<'a> {
    ui: &'a mut OpUi,
    before: OpParams,
    took: Vec<String>,
}

impl Typing<'_> {
    /// Fields took a typed number, also the one that stood there: the addresses of the
    /// values that they write.
    pub(crate) fn took(&mut self, places: &[usize]) {
        let names: Vec<String> = places.iter().filter_map(|at| name_at(write(&mut self.ui.params), *at)).collect();
        self.took.extend(names);
    }
}

impl Deref for Typing<'_> {
    type Target = OpParams;
    fn deref(&self) -> &OpParams {
        read(&self.ui.params)
    }
}

impl DerefMut for Typing<'_> {
    fn deref_mut(&mut self) -> &mut OpParams {
        write(&mut self.ui.params)
    }
}

impl Drop for Typing<'_> {
    fn drop(&mut self) {
        let mut names = std::mem::take(&mut self.took);
        if self.before.kind() == self.ui.params().kind() {
            names.extend(differing(&self.before, self.ui.params()));
        }
        self.ui.gave(&names);
    }
}

/// Where a number stands in the parameters, for the mark of its control.
fn path_of(what: &str) -> &str {
    match what {
        "ramp_entry_feed" => "links.approach.ramp_feed",
        "entry_plunge_feed" => "links.approach.plunge_feed",
        SPEED => super::merge::SPINDLE,
        other => other,
    }
}

/// The controls with an edit: what differs from `base`, and what was typed again.
pub(super) fn marks(base: &Fields, draft: &OpUi) -> Vec<Mark> {
    let mine = Fields::of_draft(draft);
    let mut paths = changed_paths(base, &mine);
    for path in draft.typed.names().map(path_of) {
        if !paths.iter().any(|p| p == path) {
            paths.push(path.to_owned());
        }
    }
    names::marks(&mine, paths)
}

impl OpUi {
    /// The parameters that the page shows.
    #[must_use]
    pub fn params(&self) -> &OpParams {
        read(&self.params)
    }

    /// The speed of its own that the page shows.
    #[must_use]
    pub fn own_speed(&self) -> Option<f64> {
        *read(&self.spindle_rpm)
    }

    /// The parameters, for an edit of the user.
    pub fn by_user(&mut self) -> Typing<'_> {
        Typing { before: self.params().clone(), ui: self, took: Vec::new() }
    }

    /// The user gave the feed `what` (its name in the file), also where it stood there.
    pub(crate) fn feed_by_user(&mut self, what: &str, feed: f64) {
        set_feed(write(&mut self.params), what, feed);
        self.gave(&[what.to_owned()]);
    }

    /// The user gave the operation the speed `rpm`, or took its own speed away.
    pub(super) fn speed_by_user(&mut self, rpm: Option<f64>) {
        *write(&mut self.spindle_rpm) = rpm;
        self.gave(&[SPEED.to_owned()]);
    }

    fn gave(&mut self, names: &[String]) {
        let Some(base) = self.base.as_deref() else { return };
        let page = Numbers { params: read(&self.params), spindle_rpm: *read(&self.spindle_rpm), tool: &self.tool };
        let stored = Numbers { params: &base.params, spindle_rpm: base.spindle_rpm, tool: &base.tool };
        for what in names {
            self.typed.give(what, page, stored, &self.stored_marks);
            self.marks.state(what);
        }
    }

    /// The parameters of a command that the page queued itself: they are the
    /// document's next ones, not an edit to apply on top of it.
    pub(crate) fn queued_params(&mut self, params: OpParams) {
        if let Some(base) = self.base.as_deref_mut() {
            base.params = params.clone();
        }
        *write(&mut self.params) = params;
    }

    /// Take the edited fields; `base` stays the operation as it stands.
    pub(crate) fn take_fields(&mut self, fields: Fields) {
        let Fields { tool, src, params, area, coolant, spindle_rpm } = fields;
        self.tool = tool;
        self.set_src(&src);
        (self.area, self.coolant) = (area, coolant);
        (*write(&mut self.params), *write(&mut self.spindle_rpm)) = (params, spindle_rpm);
    }

    /// The document has what was sent; `base` is the operation now, with its `marks`. A
    /// number that the draft has otherwise was typed after that.
    pub(crate) fn landed_as(&mut self, base: Fields, marks: NumberOrigins) {
        let mut later = differing(&base.params, self.params());
        if base.spindle_rpm != self.own_speed() {
            later.push(SPEED.to_owned());
        }
        self.base = Some(Box::new(base));
        self.typed = Typed::default();
        (self.stored_marks, self.marks) = (marks.clone(), marks);
        self.gave(&later);
    }

    /// The draft as an operation, over `op`.
    pub(super) fn drafted(&self, op: Operation) -> Operation {
        let Fields { tool, src, params, area, coolant, spindle_rpm } = Fields::of_draft(self);
        Operation { tool, src, params, area, coolant, spindle_rpm, origins: self.marks.clone(), ..op }
    }
}

/// The parameters and the speed of the draft: a value that only the setters of this file
/// write. In the tests of this crate it is the plain value, so that they can make a page
/// that no door makes; what the program itself is built of has no way around the setters.
#[cfg(not(test))]
mod value {
    #[derive(Clone, Debug, PartialEq)]
    pub struct ReadOnly<T>(T);

    impl<T> std::ops::Deref for ReadOnly<T> {
        type Target = T;
        fn deref(&self) -> &T {
            &self.0
        }
    }

    pub(super) fn new<T>(v: T) -> ReadOnly<T> {
        ReadOnly(v)
    }

    pub(super) fn read<T>(v: &ReadOnly<T>) -> &T {
        &v.0
    }

    pub(super) fn write<T>(v: &mut ReadOnly<T>) -> &mut T {
        &mut v.0
    }
}
#[cfg(test)]
mod value {
    pub type ReadOnly<T> = T;

    pub(super) fn new<T>(v: T) -> T {
        v
    }

    pub(super) fn read<T>(v: &T) -> &T {
        v
    }

    pub(super) fn write<T>(v: &mut T) -> &mut T {
        v
    }
}
