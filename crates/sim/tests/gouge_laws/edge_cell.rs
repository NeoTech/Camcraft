//! #7089: a column holds one height, so a cell at a part edge or under
//! an overhang is not a gouge the post can charge. A ball finish that
//! runs off the lip crosses those columns in open air; the exact sweep
//! of the same moves stays clear of the model, and the column check
//! used to report the cells below the model. It now leaves them
//! unjudged. A cut into the lip's own top still reports.
//! Provenance: our own fixture of the height-field limit stated in
//! `stock_sim` (one top per cell, blind under an overhang). Nothing
//! from vendor binaries or output.
//!
//! Gate map: covers camcraft_sim::stock_sim (deviate, wall_slack).

use camcraft_sim::cl::{Move, MoveKind};
use camcraft_sim::geometry::{Point3, cube};
use camcraft_sim::stock_sim::{
    Backend, DEV_TOL, Deviation, FIELD_BAND, SimOp, Stock, envelope_scan, unjudged_edge_line,
};

const CELL: f64 = 0.25;
const R: f64 = 3.0;
const X0: f64 = -6.0;
const Y0: f64 = -6.0;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn feed(from: Point3, to: Point3) -> Move {
    Move::new(MoveKind::Feed, from, to, Some(500.0))
}

/// A slab x >= 0, z 8..10. The lip corner the finish rolls off is (0, 8).
fn slab() -> Vec<camcraft_sim::geometry::Triangle> {
    cube(p(0.0, -4.0, 8.0), p(8.0, 4.0, 10.0)).facets.to_vec()
}

fn judged(b: Backend, moves: &[Move]) -> Deviation {
    let mut s = Stock::block(b, X0, Y0, 10.0, 6.0, 20.0, CELL).expect("test block");
    s.simulate(&[SimOp {
        moves,
        radius: R,
        ball: true,
        cone: None,
        corner: None,
    }])
    .expect("program runs");
    s.deviate(&slab(), DEV_TOL).expect("verdict")
}

fn engines() -> [Backend; 2] {
    [Backend::Column, Backend::Field { band: FIELD_BAND }]
}

/// Tip path of a ball whose centre stays one radius from the lip
/// corner, down and out, so the sphere crosses the edge columns in
/// the air under the slab.
fn under_lip() -> Vec<Move> {
    let a = 45.0_f64.to_radians();
    let cx = -R * a.sin();
    let tip = 8.0 - R * a.cos() - R;
    vec![feed(p(cx, -3.0, tip), p(cx, 3.0, tip))]
}

#[test]
fn a_finish_that_runs_off_an_edge_is_not_below_the_model() {
    let moves = under_lip();
    let env = envelope_scan(&slab(), &moves, R, DEV_TOL).expect("sweep");
    assert!(
        env.gouge_mm <= DEV_TOL,
        "the exact sweep shows a gouge of {}",
        env.gouge_mm
    );
    for b in engines() {
        let d = judged(b, &moves);
        assert_eq!(
            d.gouge_cells, 0,
            "{b:?}: the edge cells are not below the model ({})",
            d.max_gouge
        );
        if matches!(b, Backend::Column) {
            assert!(
                d.unjudged_cells > 0,
                "the column says it did not judge the edge"
            );
            let line = unjudged_edge_line(d.unjudged_cells).expect("the post line");
            assert!(line.starts_with("not judged:"), "{line}");
            let nan = d.dev.iter().enumerate().any(|(i, v)| {
                let ix = i % d.cells_x;
                let x = X0 + (ix as f64 + 0.5) * CELL;
                (x - 0.125).abs() < 1e-9 && v.is_nan()
            });
            assert!(
                nan,
                "the edge column is not judged, not a gouge and not clean"
            );
        }
    }
}

#[test]
fn a_real_gouge_at_an_edge_still_reports() {
    // Tip 1 mm under the slab's top, on the top, just in from the lip.
    let moves = [feed(p(0.5, -3.0, 9.0), p(0.5, 3.0, 9.0))];
    for b in engines() {
        let d = judged(b, &moves);
        assert!(
            d.gouge_cells > 0,
            "{b:?}: a cut into the edge still reports"
        );
        assert!((d.max_gouge - 1.0).abs() < 1e-2, "{b:?}: {}", d.max_gouge);
    }
}
