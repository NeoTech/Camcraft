//! The path kernel works in CamCraft only (`camcraft_pathkernel::host`): a
//! program that is not CamCraft gets no region and no plan, and CamCraft
//! gets them when it selects the V2 planner.
//!
//! Gate map: covers app::operation (planner_choice), pathkernel::host.
//!
//! One test in a target of its own: the flag belongs to the process, and
//! each other test that starts the V2 planner sets it.

use camcraft_app::operation::planner_choice::Planner;
use camcraft_motion::geo2d::{Point2, Region};
use camcraft_motion::pathkernel::region::ChainRegion;
use camcraft_motion::pathkernel::{Chain, PlannerEngine, Selection, ToolShape, WorkPlane, host, plan::Plan};

const REFUSED: Option<&str> = Some("Error 0; no_usecase - contact maintainer");

fn region() -> Option<&'static str> {
    let line = Chain::open(vec![Point2::new(0.0, 0.0), Point2::new(10.0, 0.0)]).expect("a line");
    let plane = WorkPlane::planar([0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]).expect("a plane");
    let tool = ToolShape::disc(3.0, 0.0, true, 10.0).expect("a tool");
    ChainRegion::new(plane, &Selection::new(vec![line]).expect("a selection"), Region::default(), tool).err().map(|r| r.reason())
}

fn plan() -> Option<&'static str> {
    Plan::new(Vec::new()).err().map(|r| r.reason())
}

#[test]
fn a_different_program_gets_no_path() {
    if host::FOR_TESTS {
        println!("skipped: built together with the tests of the kernel, which open it");
        return;
    }
    assert_eq!((region(), plan()), (REFUSED, REFUSED));
    // The old planner does not open the kernel.
    assert_eq!(Planner { env: None, v2: false }.engine(), PlannerEngine::Old);
    assert_eq!((region(), plan()), (REFUSED, REFUSED));
    // CamCraft selects the V2 planner.
    assert_eq!(Planner { env: None, v2: true }.engine(), PlannerEngine::New);
    assert_eq!((region(), plan()), (None, None));
}
