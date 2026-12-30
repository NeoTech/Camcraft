//! The places that a page has and that are not applied follow the part: hole
//! lists, start points, the ends of a slot. The page and the operation that it
//! was read from move together, before they are compared, applied or shown.
//! Provenance: our own page law and turn law (#8412); no vendor material.

use camcraft_app::commands::turn_places::{Lost, PagePlaces};
use camcraft_app::commands::{EditOperationPage, PageEdit};
use camcraft_app::model;
use camcraft_app::operation::OpParams;
use camcraft_app::schema::Operation;

use super::{Fields, op_of};
use crate::state::{ErrorScope, OpUi, State, World};

impl OpUi {
    /// The places of the page are those of `op`.
    pub(super) fn read_places(&mut self, world: &World, op: &Operation) {
        self.places = Some(PagePlaces::of(world, &Operation { src: self.src(), ..op.clone() }));
        self.stood = Some((self.src(), self.params.clone()));
    }

    fn moved(&self, world: &World, op: &Operation) -> bool {
        let (Some(base), Some(places)) = (&self.base, &self.places) else { return false };
        places.moved(world, &Operation { src: places.src().clone(), ..op.clone() }, &base.params)
    }

    /// Take the page to where the source of its places lies now. True when a
    /// pending place does not lie there any more.
    fn follow(&mut self, world: &World, op: &Operation) -> bool {
        let moved = self.moved(world, op);
        let src = self.src();
        let (Some(base), Some(places)) = (self.base.as_deref_mut(), &self.places) else { return false };
        // A place that the user made after the new Source was on the page is
        // of the new Source.
        let looked = self.stood.as_ref().is_some_and(|(stood, _)| *stood == src);
        let made = self.stood.as_ref().is_some_and(|(_, params)| *params != self.params);
        let again = looked && self.stood.as_ref().is_some_and(|(_, params)| PagePlaces::pending(params, &self.params));
        if !moved && looked && !made && *places.src() == base.src && base.src == op.src {
            return false;
        }
        if base.src != op.src {
            PagePlaces::untouched(&op.params, &mut base.params, &mut self.params);
        }
        let of = Operation { src: places.src().clone(), ..op.clone() };
        let lost = if moved || of.src != base.src { places.follow(world, &of, &mut base.params, &mut self.params) } else { Lost::default() };
        // A new place under another Source takes no other place over: those have to
        // lie there too.
        let mut late = Lost::default();
        if again && src != of.src && let Some((_, before)) = &self.stood {
            let mut before = before.clone();
            if moved || of.src != base.src {
                let _ = places.follow(world, &of, &mut base.params.clone(), &mut before);
            }
            late = PagePlaces::adopt(world, &Operation { src: src.clone(), ..op.clone() }, &before, &base.params, &mut self.params);
        }
        let lost = lost.and(late);
        self.lost = self.lost.and(lost);
        // A place belongs to the source on which it was made, until it is applied
        // or made again.
        let page = Operation { src: src.clone(), params: self.params.clone(), ..op.clone() };
        let own = src == of.src || again || !PagePlaces::pending(&base.params, &self.params)
            || places.owns(world, &page);
        self.places = Some(PagePlaces::of(world, if own { &page } else { &of }));
        self.stood = Some((src, self.params.clone()));
        lost.any()
    }
}

impl State {
    /// THE RULE: the page stands on the source of its places when the window takes a click or
    /// a key. The document changes while commands run (`run`, and the drain of
    /// a frame), and this is their last step. So each place is made where the
    /// source lies at that moment, and each move takes it along once, in any
    /// order of the two within a frame.
    ///
    /// It is also their first step: a source that was chosen since then is read
    /// before it moves, and a door outside the commands (an import that lands
    /// in a hidden window) is caught up.
    pub(crate) fn page_to_the_part(&mut self) {
        let Some(op) = self.entity_of_draft(&self.op_ui).and_then(|e| model::operation_of(&self.world, &e)) else { return };
        self.follow_open_page(&op);
    }

    pub(crate) fn page_before_commands(&mut self) {
        #[cfg(test)]
        if op_of(self, &self.op_ui.name).is_some_and(|op| self.op_ui.moved(&self.world, &op)) {
            self.op_page.late += 1;
        }
        self.page_to_the_part();
    }

    pub(super) fn follow_open_page(&mut self, op: &Operation) {
        if self.op_ui.follow(&self.world, op) {
            let name = self.op_ui.name.clone();
            self.places_dropped(&name);
        }
    }

    /// The same for a page that waits to be applied.
    pub(super) fn follow_draft(&mut self, draft: &mut OpUi, op: &Operation) {
        if draft.follow(&self.world, op) {
            self.places_dropped(&draft.name);
        }
    }

    /// A later line of the same frame does not hide it (`say_applied_edits`).
    fn places_dropped(&mut self, name: &str) {
        let line = format!("{}: the part moved or changed, and places that were not applied could not follow it. They are dropped: pick them again", self.op_label(name));
        *self.status = line.clone();
        self.op_page.dropped_places = Some(line);
    }

    /// A pick that waits in the queue keeps the page that it was made on.
    pub(crate) fn picked_on(&self, name: &str, op: &Operation, picked: &OpParams) -> Box<OpUi> {
        let mut page = OpUi::from_op(name, op);
        page.read_places(&self.world, op);
        page.params = picked.clone();
        Box::new(page)
    }

    /// Whether the part moved since that page: a command stood before the pick.
    pub(crate) fn picked_elsewhere(&self, page: &OpUi) -> bool {
        op_of(self, &page.name).is_some_and(|op| page.moved(&self.world, &op))
    }

    /// Whether the operation got another Source since that page.
    pub(crate) fn other_source(&self, page: &OpUi) -> bool {
        op_of(self, &page.name).zip(page.base.as_deref()).is_some_and(|(op, base)| op.src != base.src)
    }

    /// The parameters of that pick where the part lies now, when a command
    /// before it moved the part. An error: the pick has nothing left to store.
    pub(crate) fn picked_here(&mut self, mut page: OpUi) -> Result<Option<OpParams>, ()> {
        if !self.picked_elsewhere(&page) && !self.other_source(&page) {
            return Ok(None);
        }
        let Some((edit, n)) = self.edit_of_draft(&mut page) else { return Err(()) };
        if edit.lost.any() || self.other_source(&page) {
            if let Ok(command) = EditOperationPage::new(&self.world, &page.name, &edit) {
                self.land_page_edit(&page.name, command, &edit, n);
            }
            return Err(());
        }
        edit.params.map(Some).ok_or(())
    }

    /// The open page's draft as an operation, for the rows that read one;
    /// `op` itself on another page.
    pub(crate) fn drafted_operation(&self, name: &str, op: Operation) -> Operation {
        if self.op_ui.name != name {
            return op;
        }
        let Fields { tool, src, area, coolant, spindle_rpm, .. } = Fields::of_draft(&self.op_ui);
        // As the page shows it: with the feeds that run.
        Operation { tool, src, params: self.op_ui.params.clone(), area, coolant, spindle_rpm, ..op }
    }

    /// The `EditOperationPage` command. A command before it in the queue (an
    /// Undo, then Apply) can have moved the part: the edits are then read again
    /// from their page.
    pub(crate) fn run_page_edit(&mut self, draft: OpUi, edit: &PageEdit, n: usize) {
        if self.picked_elsewhere(&draft) || self.other_source(&draft) {
            self.land_draft("parameters not updated", draft);
            return;
        }
        match EditOperationPage::new(&self.world, &draft.name, edit) {
            Ok(command) => self.land_page_edit(&draft.name, command, edit, n),
            Err(why) => self.refuse(ErrorScope::Operation, format!("parameters not updated: {why}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use camcraft_app::commands::turn_places::Lost;
    use camcraft_app::commands::{AddTool, CreateOperation, CreateSetup, ImportModel, MoveModel, SetStock};
    use camcraft_app::geo2d::Point2;
    use camcraft_app::geometry::{Mesh, Point3, cube, feature};
    use camcraft_app::model;
    use camcraft_app::operation::{self, FeatureSel, GeoSel, OpType, SrcRef};
    use camcraft_app::path_picks::PathPick;
    use camcraft_app::schema::Location;
    use camcraft_app::stock::StockShape;

    use crate::op_draft::tests::open;
    use crate::state::State;

    fn top_edges(st: &State, name: &str) -> SrcRef {
        let f = model::features_of(&st.world, &model::find_by_name(&st.world, name).unwrap()).unwrap();
        SrcRef::Selection(
            feature::chains(&f)
                .into_iter()
                .filter(|c| feature::chain_points(&f, c).iter().all(|p| (p[2] - 2.0).abs() < 1e-9))
                .map(|c| GeoSel { entity: name.into(), feature: FeatureSel::Chain(c.id) })
                .collect(),
        )
    }

    /// When a move of the old source and a new place happen between two reads
    /// under another Source, `before` follows the old source so the moved old
    /// place is still recognised as old and dropped when it leaves the new Source.
    #[test]
    fn a_move_and_new_place_between_reads_under_another_source_follow_before() {
        let mut st = State::new();
        let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").unwrap().1;
        st.execute_edit(AddTool::new(&st.world, "EM-0600-4FL", tool).unwrap());
        st.execute_edit(CreateSetup::new(&st.world, None, None).unwrap());
        for name in ["Plate", "B"] {
            let mesh = Mesh::from_facets(cube(Point3::new(-30.0, -15.0, -5.0), Point3::new(30.0, 15.0, 2.0)).facets.to_vec());
            st.execute_edit(ImportModel::from_mesh(name, mesh));
        }
        let stock = StockShape::Box { dx: 240.0, dy: 300.0, dz: 10.0 };
        st.execute_edit(SetStock::new(&st.world, stock, Location { pos: Point3::new(0.0, 0.0, -5.0), ..Default::default() }).unwrap());
        let src_a = top_edges(&st, "Plate");
        let src_b = top_edges(&st, "B");
        let params = operation::seed_params(OpType::Contour.ordinal());
        st.execute_edit(CreateOperation::new(&st.world, "Cut", "EM-0600-4FL", src_a, params).unwrap());
        open(&mut st, "Cut");
        st.drain_actions();

        // Pick a start on Plate (which overlaps B at the origin), then read.
        st.op_ui.params.path_picks_mut().unwrap().start = vec![PathPick::xy(Point2::new(30.0, 5.0))];
        st.drain_actions();

        // Switch the page's Source to B (unapplied), then read. `places` stays
        // on Plate while `stood` records B with the pending start at (30, 5).
        st.op_ui.set_src(&src_b);
        st.drain_actions();

        // Between two reads: move Plate away to Y=80 AND add a new exit on B.
        st.execute_edit(MoveModel::new(&st.world, "Plate", Location { pos: Point3::new(0.0, 80.0, 0.0), ..Default::default() }).unwrap());
        st.op_ui.params.path_picks_mut().unwrap().exit = vec![PathPick::xy(Point2::new(-30.0, 5.0))];

        // On the next read, `before` follows Plate to (30, 85), so `adopt` sees
        // that the moved start is old and off B, and drops it with Lost::NOTES[1].
        st.page_to_the_part();
        assert!(st.op_ui.lost.any(), "expected lost start, got {:?}", st.op_ui.lost);
        assert!(st.op_ui.params.path_picks().start.is_empty(), "start should be dropped back to stored");

        st.apply_operation_params("Cut");
        st.drain_actions();
        let e = model::find_by_name(&st.world, "Cut").unwrap();
        let notes = model::operation_meta_of(&st.world, &e).needs_review;
        assert!(notes.iter().any(|n| n == Lost::NOTES[1]), "missing dropped-start note: {notes:?}");
    }
}
