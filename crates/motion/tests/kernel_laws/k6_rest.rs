//! #3753 (slice 2, K6 of the path kernel): rest machining of the 2D Pocket
//! on the kernel (`machining2d::rest_pocket_on_kernel`):
//! - the kernel plans the rest pocket of the entered previous tool, for
//!   Waterline, Auto (read as Waterline) and Offset rings;
//! - each cut is in the pocket's own cutter-centre area (no wall is cut)
//!   and near the rest area, and the tool reaches each sharp corner;
//! - no level has an uncut area;
//! - no rapid ends under the stock top: the previous tool is trusted for
//!   the plan only, never for a rapid;
//! - each refusal is by name.

use super::fixture::{R, TOP, pocket_params, rect, region};
use camcraft_motion::cl::MoveKind;
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Point2, Region};
use camcraft_motion::machining2d::{
    KERNEL_POCKET_NOTE, KERNEL_POCKET_ZIGZAG, PassStart, PocketParams, PocketStrategy, REST_NEEDS_STOCK, RestParams, RestSource, StartSide, kernel_rest_areas, pocket_on_kernel,
    rest_plan, rest_pocket_kernel_plans, rest_pocket_on_kernel,
};
use camcraft_motion::pathkernel::plan::Step;

/// A 70 x 50 pocket with sharp corners: a 24 mm tool leaves rest in each corner.
fn plate() -> Region {
    region(vec![rect(-35.0, -25.0, 35.0, 25.0)])
}

fn previous() -> RestParams {
    RestParams { source: RestSource::EnteredTool, previous_tool_diameter: 24.0, previous_corner_radius: 0.0, previous_stock_to_leave: 0.0, allowance: 0.5 }
}

/// The ring parameters of the fixture (tool radius 4), two levels, with the entry `entry`.
fn params(strategy: PocketStrategy, entry: Entry3D) -> PocketParams {
    PocketParams { entry, bottom_z: -4.0, ..pocket_params(strategy) }
}

/// The XY points of each cut of the plans, level by level.
fn cut_points(region: &Region, p: &PocketParams) -> Vec<Point2> {
    let k = rest_pocket_kernel_plans(region, p, &previous()).unwrap_or_else(|e| panic!("the kernel plans the rest pocket: {e}"));
    for (l, _, _) in &k.levels {
        assert!(l.gaps.is_empty(), "no level has an uncut area: {:?}", l.gaps);
    }
    k.levels
        .iter()
        .flat_map(|(l, _, _)| l.plan.steps().iter())
        .filter_map(|s| if let Step::Cut(c) = s { Some(c.curve().pts().iter().map(|q| q.at()).collect::<Vec<_>>()) } else { None })
        .flatten()
        .collect()
}

#[test]
fn the_kernel_plans_the_rest_pocket_in_the_rest_area() {
    let pocket = plate();
    for strategy in [PocketStrategy::Waterline, PocketStrategy::Auto, PocketStrategy::OffsetRings] {
        let p = params(strategy, Entry3D::Plunge);
        let path = rest_pocket_on_kernel(&pocket, &p, &previous()).unwrap_or_else(|e| panic!("{strategy:?}: {e}"));
        eprintln!("{strategy:?}: {} moves, notes {:?}", path.moves.len(), path.notes);
        assert!(path.notes.iter().any(|n| n == KERNEL_POCKET_NOTE), "{strategy:?}: the status line names the kernel");
        assert!(path.notes.iter().any(|n| n.contains("rest machining trusts the entered previous tool (24 mm")), "{strategy:?}: the status line names the trusted tool: {:?}", path.notes);
        let plan = rest_plan(&pocket, p.tool_diameter, p.stock_to_leave, &previous()).expect("rest plan");
        // 10 um: the offsets of the two region stages (5 um each).
        let own = pocket.offset(-R + 0.01).expect("the pocket's centre area");
        let near = plan.rest.offset(R + 0.5).expect("the reach onto the rest area");
        let pts = cut_points(&pocket, &p);
        assert!(!pts.is_empty(), "{strategy:?}: the kernel cuts");
        for q in &pts {
            assert!(own.contains(*q), "{strategy:?}: a cut at ({:.3}, {:.3}) is out of the pocket's centre area (a wall is cut)", q.x, q.y);
            assert!(near.contains(*q), "{strategy:?}: a cut at ({:.3}, {:.3}) is far from the rest area", q.x, q.y);
        }
        // The tool reaches each sharp corner: a cut passes the centre that touches the two walls.
        for (sx, sy) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
            let c = Point2::new(sx * (35.0 - R), sy * (25.0 - R));
            let d = pts.iter().map(|q| (q.x - c.x).hypot(q.y - c.y)).fold(f64::INFINITY, f64::min);
            assert!(d <= 0.05, "{strategy:?}: no cut reaches the corner at ({}, {}): {d:.3} mm away", c.x, c.y);
        }
        // The rest pass is shorter than the plain pocket of the kernel.
        let feed = |t: &camcraft_motion::cl::Toolpath| -> f64 {
            t.moves.windows(2).filter(|w| w[1].kind != MoveKind::Rapid).map(|w| (w[1].to.x - w[0].to.x).hypot(w[1].to.y - w[0].to.y)).sum()
        };
        let closed = StartSide { start: PassStart::Auto, stock: None, around_part: false };
        let plain_strategy = if strategy == PocketStrategy::Auto { PocketStrategy::Waterline } else { strategy };
        let plain = pocket_on_kernel(&pocket, &params(plain_strategy, Entry3D::Helix), &[], &closed).expect("the plain pocket");
        assert!(feed(&path) < feed(&plain), "{strategy:?}: the rest pass ({:.1} mm) is not shorter than the plain pocket ({:.1} mm)", feed(&path), feed(&plain));
    }
}

/// The three areas that the kernel reads: the cut area is in the pocket,
/// the stock stands in the rest area, and the cleared area is the pocket
/// less the rest area (it holds no rest material).
#[test]
fn the_rest_areas_stay_in_the_pocket() {
    let pocket = plate();
    let p = params(PocketStrategy::Waterline, Entry3D::Plunge);
    let plan = rest_plan(&pocket, p.tool_diameter, p.stock_to_leave, &previous()).expect("rest plan");
    let a = kernel_rest_areas(&pocket, &p, &plan).expect("areas");
    assert!(a.cut.difference(&pocket).expect("difference").area().abs() < 1e-6, "the cut area is in the pocket");
    assert!(a.cleared.intersect(&plan.rest).expect("intersect").area().abs() < 1e-6, "the cleared area holds no rest material");
    assert!((a.cleared.area().abs() + plan.rest.area().abs() - pocket.area().abs()).abs() < 1e-3, "the cleared area and the rest area are the pocket");
    assert!((a.stands.area() - plan.rest.area()).abs() < 1e-9, "the stock stands in the rest area");
    // A wall corner that points into the pocket, with rest on its two
    // sides: the grown centre area turns round it as an arc of chords,
    // and the pocket clips it.
    let notched = region(vec![vec![
        Point2::new(-35.0, -25.0),
        Point2::new(35.0, -25.0),
        Point2::new(35.0, 15.0),
        Point2::new(25.0, 15.0),
        Point2::new(25.0, 25.0),
        Point2::new(-35.0, 25.0),
    ]]);
    let plan = rest_plan(&notched, p.tool_diameter, p.stock_to_leave, &previous()).expect("rest plan");
    let a = kernel_rest_areas(&notched, &p, &plan).expect("areas");
    let out = a.cut.difference(&notched).expect("difference").area().abs();
    assert!(out < 1e-9, "the cut area of the notched pocket is in the pocket: {out:e} mm2 is out of it");
}

/// The previous tool is trusted for the plan, never for a rapid: each
/// move that ends under the stock top is a feed or a plunge, for each
/// entry that the op can ask.
#[test]
fn the_rest_pocket_never_moves_at_rapid_under_the_top() {
    for entry in [Entry3D::Plunge, Entry3D::Helix, Entry3D::Ramp] {
        let path = match rest_pocket_on_kernel(&plate(), &params(PocketStrategy::Waterline, entry), &previous()) {
            Ok(p) => p,
            Err(e) => {
                // A refusal by name of a kernel stage: no output.
                eprintln!("{entry:?}: refused: {e}");
                assert!(e.to_string().contains("2D Pocket on the path kernel: "), "{entry:?}: {e}");
                continue;
            }
        };
        let low: Vec<_> = path.moves.iter().filter(|m| m.kind == MoveKind::Rapid && m.to.z < TOP - 1e-9).collect();
        assert!(low.is_empty(), "{entry:?}: a rapid ends under the stock top: {low:?}");
        // Each move under the stock top (the entries, the links and the
        // exits too) keeps the tool centre in the pocket's own centre area.
        let own = plate().offset(-R + 0.01).expect("the pocket's centre area");
        for m in path.moves.iter().filter(|m| m.to.z < TOP - 1e-9) {
            assert!(own.contains(Point2::new(m.to.x, m.to.y)), "{entry:?}: a move under the top ends at ({:.3}, {:.3}), out of the pocket's centre area", m.to.x, m.to.y);
        }
    }
    // The Plunge entry is planned (a cleared column), not refused.
    rest_pocket_on_kernel(&plate(), &params(PocketStrategy::Waterline, Entry3D::Plunge), &previous()).expect("the rest pocket enters in the cleared area");
}

#[test]
fn the_rest_pocket_refusals_are_by_name() {
    let p = params(PocketStrategy::Waterline, Entry3D::Plunge);
    let refused = |p: &PocketParams, r: &RestParams, area: &Region| rest_pocket_on_kernel(area, p, r).expect_err("refused by name").to_string();
    // Zigzag: the rows go with slice 3 of #3753.
    let e = refused(&params(PocketStrategy::Zigzag, Entry3D::Plunge), &previous(), &plate());
    assert!(e.contains(KERNEL_POCKET_ZIGZAG), "{e}");
    let e = refused(&params(PocketStrategy::Adaptive, Entry3D::Plunge), &previous(), &plate());
    assert!(e.contains("Adaptive"), "{e}");
    // The rest stock of the previous operations never falls back to the entered tool.
    let e = refused(&p, &RestParams { source: RestSource::PreviousOperations, ..previous() }, &plate());
    assert!(e.contains(REST_NEEDS_STOCK), "{e}");
    let e = refused(&p, &RestParams { previous_tool_diameter: 2.0 * R, ..previous() }, &plate());
    assert!(e.contains("previous tool larger than this one"), "{e}");
    // A round pocket: the previous tool reached everything.
    let round: Vec<Point2> = (0..128)
        .map(|k| {
            let a = f64::from(k) * std::f64::consts::TAU / 128.0;
            Point2::new(30.0 * a.cos(), 30.0 * a.sin())
        })
        .collect();
    let e = refused(&p, &RestParams { allowance: 0.0, ..previous() }, &region(vec![round]));
    assert!(e.contains("no rest material"), "{e}");
}
