//! Pins of what a new operation starts from (flow slice 12, 12e, O11).
//! Provenance: our own pins over `seed_part`.

use super::*;
use crate::operation::seed_params;

#[test]
fn a_contour_and_the_pocket_kinds_wait_for_picks() {
    for kind in [OpType::Contour, OpType::Pocket, OpType::Adaptive2D, OpType::Offset2D, OpType::Slot, OpType::Circular] {
        assert_eq!(unpicked_source(kind), SrcRef::Selection(Vec::new()), "{kind:?}");
    }
    for kind in [OpType::Face, OpType::Drill, OpType::Engrave, OpType::Finish3D] {
        assert_eq!(unpicked_source(kind), SrcRef::Stock, "{kind:?}");
    }
}

#[test]
fn a_new_marking_operation_cuts_a_depth_below_its_top() {
    for (kind, depth) in [(OpType::Engrave, ENGRAVE_DEPTH), (OpType::Trace, TRACE_DEPTH)] {
        let mut p = seed_params(kind as usize);
        marking_depth(&mut p);
        let (OpParams::Engrave { top_z, bottom_z, .. } | OpParams::Trace { top_z, bottom_z, .. }) = p else { panic!("{kind:?}") };
        assert_eq!(bottom_z.reference, top_z.reference);
        assert!((top_z.offset - bottom_z.offset - depth).abs() < 1e-12, "{kind:?}");
    }
    // No other kind moves.
    let mut c = seed_params(OpType::Contour as usize);
    let before = c.clone();
    marking_depth(&mut c);
    assert_eq!(c, before);
}

#[test]
fn a_kind_that_waits_says_what_to_pick_on_the_source_row() {
    let op = crate::schema::Operation {
        tool: String::new(),
        src: unpicked_source(OpType::Slot),
        params: seed_params(OpType::Slot as usize),
        stamp: None,
        setup: None,
        area: Default::default(),
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false,
        spindle_rpm: None,
        origins: Default::default(),
    };
    let why = nothing_picked(&op).expect("a Slot with no pick waits");
    assert!(format!("{why:?}").contains("no slot is picked yet"), "{why:?}");
    let stock = crate::schema::Operation { src: SrcRef::Stock, ..op };
    assert!(nothing_picked(&stock).is_none());
}

/// A document that holds an operation which waits for its picks saves and
/// opens again; the generator refuses the operation by name. A selection
/// with an empty entity name stays a corrupt file.
#[test]
fn a_waiting_contour_survives_save_and_open_and_is_still_refused() {
    use crate::commands::{AddTool, CreateOperation, History, SetStock};
    use crate::schema::Location;
    use crate::stock::StockShape;
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 20.0 }, Location::default()).expect("stock"));
    let (_, tool) = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").expect("catalog");
    h.execute(&world, AddTool::new(&world, "mill", tool).expect("tool"));
    let params = seed_params(OpType::Contour as usize);
    let cmd = CreateOperation::new(&world, "Contour1", "mill", unpicked_source(OpType::Contour), params).expect("a waiting Contour is made");
    h.execute(&world, cmd);
    let text = crate::project::save_text(&world).expect("a document with a waiting operation saves");
    assert!(crate::project::load_document_text(&text).is_ok(), "and opens again");
    let e = crate::model::find_by_name(&world, "Contour1").expect("op");
    let op = crate::model::operation_of(&world, &e).expect("op");
    assert!(nothing_picked(&op).is_some(), "the waiting Contour is refused by name");
}
