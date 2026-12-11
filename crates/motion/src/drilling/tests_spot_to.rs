//! #897: spot to a stated mouth diameter - the depth is the point's cone,
//! a hole too shallow for it is refused, and a plain Spot keeps its 2 mm.

use super::tests::drill_tool;
use super::*;
use crate::cl::CycleKind;
use crate::geo2d::Point2;
use crate::tools::{Tool, ToolKind};

fn hole(floor: f64) -> Hole {
    Hole { xy: Point2::new(10.0, 10.0), radius: 3.0, entry_z: 10.0, floor_z: floor, through: false, stepped: false }
}

fn spot_tool(angle: f64) -> Tool {
    Tool { kind: ToolKind::SpotDrill, tip_angle: angle, flute_len: 12.0, ..drill_tool(8.0) }
}

fn params<'a>(tool: &'a Tool, holes: &'a [Hole], cycle: CycleChoice) -> CycleParams<'a> {
    CycleParams {
        material_top: &[],
        through_clear: crate::drilling::THROUGH_CLEAR,
        break_through_from: BreakThroughFrom::default(),
        clearance_z: 15.0,
        r_z: 10.0,
        hop_z: None,
        bottom_z: None,
        cycle,
        peck: 0.0,
        dwell: 0.0,
        feed: 300.0,
        plunge_feed: 100.0,
        tool,
        holes,
    }
}

#[test]
fn the_choice_stores_whole_micrometres_and_refuses_nonsense() {
    assert_eq!(CycleChoice::spot_to(6.35), Ok(CycleChoice::SpotTo { mouth_um: 6350 }));
    assert_eq!(CycleChoice::spot_to(6.35).ok().and_then(|c| c.spot_mouth()), Some(6.35));
    assert_eq!(CycleChoice::Spot.spot_mouth(), None);
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY, 0.0001, 501.0] {
        assert!(CycleChoice::spot_to(bad).is_err(), "{bad}");
    }
}

#[test]
fn a_90_degree_spot_to_6_mm_cuts_3_mm_deep() {
    let tool = spot_tool(90.0);
    let hs = [hole(2.0)];
    let t = drill(&params(&tool, &hs, CycleChoice::spot_to(6.0).unwrap())).unwrap();
    assert_eq!(t.cycles[0].kind, CycleKind::Spot);
    assert!((t.cycles[0].bottom_z - 7.0).abs() < 1e-9, "10 - 6 / 2 / tan(45) = 7: {}", t.cycles[0].bottom_z);
}

#[test]
fn the_depth_follows_the_point_angle() {
    let hs = [hole(2.0)];
    let deep = spot_tool(60.0);
    let t = drill(&params(&deep, &hs, CycleChoice::spot_to(4.0).unwrap())).unwrap();
    assert!((t.cycles[0].bottom_z - (10.0 - 2.0 * 3.0_f64.sqrt())).abs() < 1e-9, "{}", t.cycles[0].bottom_z);
    let flat = spot_tool(120.0);
    let t = drill(&params(&flat, &hs, CycleChoice::spot_to(4.0).unwrap())).unwrap();
    assert!((t.cycles[0].bottom_z - (10.0 - 2.0 / 3.0_f64.sqrt())).abs() < 1e-9, "{}", t.cycles[0].bottom_z);
}

#[test]
fn a_hole_too_shallow_for_the_mouth_is_refused_not_shortened() {
    let tool = spot_tool(90.0);
    let hs = [hole(8.0)];
    let e = drill(&params(&tool, &hs, CycleChoice::spot_to(6.0).unwrap())).unwrap_err();
    assert!(e.to_string().contains("to its floor"), "{e}");
}

#[test]
fn a_mouth_wider_than_the_tool_or_a_zero_mouth_is_refused() {
    let tool = spot_tool(90.0);
    let hs = [hole(2.0)];
    let e = drill(&params(&tool, &hs, CycleChoice::spot_to(9.0).unwrap())).unwrap_err();
    assert!(e.to_string().contains("wider"), "{e}");
    let e = drill(&params(&tool, &hs, CycleChoice::SpotTo { mouth_um: 0 })).unwrap_err();
    assert!(e.to_string().contains("no diameter"), "{e}");
}

#[test]
fn a_center_drill_is_refused_by_name() {
    let tool = Tool { kind: ToolKind::CenterDrill, tip_angle: 60.0, tip_diameter: 2.0, width: 3.0, flute_len: 12.0, ..drill_tool(8.0) };
    let hs = [hole(2.0)];
    let e = drill(&params(&tool, &hs, CycleChoice::spot_to(6.0).unwrap())).unwrap_err();
    assert!(e.to_string().contains("center drill is not cut yet"), "{e}");
    let e = drill(&params(&tool, &hs, CycleChoice::Spot)).unwrap_err();
    assert!(e.to_string().contains("center drill is not cut yet"), "{e}");
}

#[test]
fn a_plain_spot_keeps_its_two_millimetres_and_a_stated_bottom_beside_a_mouth_is_refused() {
    let tool = spot_tool(90.0);
    let hs = [hole(2.0)];
    let t = drill(&params(&tool, &hs, CycleChoice::Spot)).unwrap();
    assert!((t.cycles[0].bottom_z - 8.0).abs() < 1e-9);
    let mut p = params(&tool, &hs, CycleChoice::spot_to(6.0).unwrap());
    p.bottom_z = Some(5.0);
    let e = drill(&p).unwrap_err();
    assert!(e.to_string().contains("remove the stated bottom"), "{e}");
}
