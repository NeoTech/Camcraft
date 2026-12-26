//! #8124: the exit pick under an open boundary that turns the rows. The picks
//! are stated in the part's frame: the facer and the reading of what a
//! bull-nose leaves beside a hole must both get them in the turned one.
//!
//! Gate map (#8124): covers app::operation (boundary_turn, generate Face arm).

#[path = "../area_support/mod.rs"]
mod area_support;

use area_support::*;
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::Mesh;
use camcraft_app::path_picks::{PathPick, PathPicks};
use camcraft_app::tools::{Tool, ToolKind};

/// The Face of `src` with `tool` at `step` on the west side of an open
/// boundary along the part's east edge, X `east`: its rows run along Y.
fn west_of(world: &World, (src, tool, east): (SrcRef, &str, f64), step: f64, ends: PathPicks) -> Toolpath {
    let mut p = face(10.0);
    if let OpParams::Face { stepover, picks, .. } = &mut p {
        (*stepover, *picks) = (step, ends.into());
    }
    let edge = rim_edge(world, |q| (q[0] - east).abs() < 1e-9);
    let area = AreaControls { open: Some(OpenBoundary { picks: pick("part", edge), side: ChainSide::Inside }), ..Default::default() };
    run(world, &Operation { tool: tool.into(), ..op(src, p, area) }).unwrap_or_else(|e| panic!("{step}: {e}")).0
}

fn ends(start: (f64, f64), exit: (f64, f64)) -> PathPicks {
    let of = |(x, y)| vec![PathPick::xy(Point2::new(x, y))];
    PathPicks { start: of(start), exit: of(exit), tabs: Vec::new() }
}

fn took_one_more_row(t: &Toolpath) -> bool {
    t.notes.iter().any(|n| n.starts_with(camcraft_app::machining2d::EXIT_STEPOVER_NOTE))
}

#[test]
fn an_exit_across_an_open_boundary_along_y_is_reached_on_both_sides() {
    // The stock west of X 20: the rows stand at X -30 to 15 and end at Y -40
    // or 40, so the exit's Y names the side. One of the two takes one more row.
    let world = block_world();
    for step in [6.0, 7.0] {
        let more = [34.0, -34.0].map(|y| {
            let t = west_of(&world, (SrcRef::Stock, TOOL, 20.0), step, ends((-34.0, -34.0), (19.0, y)));
            let f = feeds(&t);
            let (first, last) = (f[0], f[f.len() - 1]);
            assert!((first.x + 30.0).abs() < EPS && first.y < 0.0, "{step}: in at the start corner: {first:?}");
            assert!((last.x - 15.0).abs() < EPS && (last.y - 40.0 * y.signum()).abs() < EPS, "{step}: out beside the exit (19, {y}): {last:?}");
            took_one_more_row(&t)
        });
        assert_ne!(more[0], more[1], "{step}: one side needs the other row count");
    }
}

/// A 60 x 60 plate about the origin, `dz` high, with a 21 x 20 hole through it.
fn holed_plate(dz: f64) -> Mesh {
    let bar = |x0: f64, y0: f64, x1: f64, y1: f64| cube(Point3::new(x0, y0, 0.0), Point3::new(x1, y1, dz)).facets.to_vec();
    Mesh::from_facets([bar(-30.0, -30.0, -13.0, 30.0), bar(8.0, -30.0, 30.0, 30.0), bar(-13.0, -30.0, 8.0, -10.0), bar(-13.0, 10.0, 8.0, 30.0)].concat())
}

/// The flat of the 10 mm bull-nose is 8 mm. Eight rows at 8 mm over the 50 mm
/// between the outer ones end on the start's side; nine stand at 6.25 mm.
/// The hole goes through the stock too: an open boundary faces the stock.
#[test]
fn the_strip_beside_a_hole_is_read_on_the_turned_rows() {
    let world = world_with(Some(ImportModel::from_mesh("part", holed_plate(10.0))), 0.0, 10.0);
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("blank", holed_plate(14.0)));
    h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "blank".into() }, Location::default()).expect("stock"));
    let mill = model::tool_of(&world, &model::find_by_name(&world, TOOL).expect("tool")).expect("mill");
    h.execute(&world, AddTool::new(&world, "Bull", Tool { kind: ToolKind::BullNose, corner_r: 1.0, ..mill }).expect("bull"));
    let run = |step, k| west_of(&world, (SrcRef::Stock, "Bull", 30.0), step, k);
    let [typed, used] = [8.0, 6.25].map(|step| run(step, PathPicks::default()).lost);
    assert!(!typed.is_empty() && !used.is_empty() && typed != used, "the strip depends on the rows: {typed:?} {used:?}");
    // The exit's Y names the side; its X, read as the side, says the opposite.
    for (exit, more, lost) in [((-29.0, 29.0), true, &used), ((29.0, -29.0), false, &typed)] {
        let t = run(8.0, ends((-29.0, -29.0), exit));
        assert_eq!(took_one_more_row(&t), more, "{exit:?}: {:?}", t.notes);
        assert_eq!(&t.lost, lost, "{exit:?}: the rows that are cut: {:?}", t.notes);
    }
}
