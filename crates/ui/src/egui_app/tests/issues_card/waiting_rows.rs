//! A Drill with no hole in its list and no path reads "Waiting for picks": an
//! attention row with the pick button, not a failure. It holds the post as a
//! path never made does, and the word goes with the first hole.
//! Gate map: covers ui::operation_state, ui::egui_app::issues_card (rows, op_rows).
//! Provenance: our own page law; no HSMWorks material consulted.

use camcraft_app::commands::{AddTool, CreateOperation, EditOperationParams};
use camcraft_app::drilling::Hole;
use camcraft_app::geo2d::Point2;
use camcraft_app::operation::{OpParams, OpType, SrcRef, seed_for_tool, seed_params};
use camcraft_app::stock::StockShape;

use super::*;
use crate::egui_app::issues_card::rows::{Level, collect};
use crate::operation_state::{OperationState, Word};

fn drill(holes: Vec<Hole>) -> State {
    let mut st = State::new();
    st.history.execute(&st.world, camcraft_app::commands::SetStock::new(&st.world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("catalog drill");
    st.history.execute(&st.world, AddTool::new(&st.world, "DR-0600", tool.clone()).expect("tool"));
    let mut p = seed_params(OpType::Drill.ordinal());
    seed_for_tool(&st.world, &mut p, &tool);
    if let OpParams::Drill { holes: list, .. } = &mut p {
        *list = holes;
    }
    st.history.execute(&st.world, CreateOperation::new(&st.world, "Drill1", "DR-0600", SrcRef::Stock, p).expect("drill"));
    st
}

fn hole() -> Hole {
    Hole { xy: Point2::new(30.0, 30.0), radius: 3.0, entry_z: 20.0, floor_z: 5.0, through: false, stepped: false }
}

fn state_of(st: &State) -> OperationState {
    OperationState::of(&st.world, &model::find_by_name(&st.world, "Drill1").expect("op"))
}

#[test]
fn a_drill_with_no_hole_waits_for_picks_and_holds_the_post() {
    let st = drill(Vec::new());
    assert_eq!(state_of(&st).word, Word::Waiting);
    assert_eq!(Word::Waiting.text(), "Waiting for picks");
    let row = collect(&st).into_iter().find(|r| r.op.as_deref() == Some("Drill1")).expect("the operation has a row");
    assert_eq!(row.level, Level::Waiting, "{row:?}");
    assert!(row.say.stops, "the post stays held: {row:?}");
    assert_eq!(row.fix.label(), crate::hole_pick::PICK_HOLES);
    assert!(camcraft_app::posting::post_hold(&st.world, false).is_err(), "nothing posts while the operation waits");
}

#[test]
fn the_first_hole_ends_the_wait() {
    let mut st = drill(Vec::new());
    let e = model::find_by_name(&st.world, "Drill1").expect("op");
    let op = model::operation_of(&st.world, &e).expect("op");
    let OpParams::Drill { .. } = op.params else { panic!("a Drill") };
    let mut next = op.params.clone();
    if let OpParams::Drill { holes, .. } = &mut next {
        holes.push(hole());
    }
    st.history.execute(&st.world, EditOperationParams::new(&st.world, "Drill1", next).expect("edit"));
    assert_ne!(state_of(&st).word, Word::Waiting, "a hole in the list: the operation is plain Never generated");
    assert_eq!(state_of(&st).word, Word::Never);
}
