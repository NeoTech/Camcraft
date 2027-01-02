//! Tests of the `SCRAPE` limit in law (d7) (#10091), moved from `rapid_stack_flutes_tests.rs`
//! (400-line law). Provenance: our own fixtures.

use super::super::super::rapid_stack::StandingStock;
use super::super::{leaning_stack_hits, leaning_stack_suspects};
use super::*;
use crate::cl::{Move, Toolpath};
use crate::geo2d::{Loop, Region};
use crate::geometry::{cube, Mesh};
use crate::tools::ToolGeom;
use crate::verify::{Mode, Warning};

type P = (f64, f64, f64);

fn bar() -> (Mesh, Region) {
    let p = Point2::new;
    let ring = Loop::new(vec![p(-5.0, -5.0), p(25.0, -5.0), p(25.0, 5.0), p(-5.0, 5.0)]).expect("loop");
    (cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(25.0, 5.0, 20.0)), Region::new(vec![ring]).expect("region"))
}

fn tool(flute_len: f64) -> ToolGeom {
    ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len, shank_radius: 1.5, shank_len: 40.0, holder_radius: 1.5, holder_len: 10.0 }
}

fn lean(deg: f64) -> Option<[f64; 3]> {
    Some([0.0, deg.to_radians().sin(), deg.to_radians().cos()])
}

fn go(kind: MoveKind, (a, b, c): P, (d, e, f): P, axis: Option<[f64; 3]>) -> Move {
    Move { rotary: None, kind, from: Point3::new(a, b, c), to: Point3::new(d, e, f), feed: None, arc: None, axis }
}

/// #10091: pins `SCRAPE = 0.2` mm on a lift out of a cut using a fine prior
/// lattice (`cell = 0.05 mm`) so lattice slack cannot mask the threshold:
/// 0.18 mm stays clear, 0.23 mm is named (red if `SCRAPE` is raised to 0.3 mm).
#[test]
fn scrape_limit_is_pinned_between_018_and_023_mm() {
    let run = |scrape: f64| {
        let r = 3.0_f64;
        let deep = (r * r - (r - scrape) * (r - scrape)).sqrt();
        let z = 20.0 - deep;
        let feed = go(MoveKind::Feed, (-15.0, -4.0, z), (10.0, -4.0, z), lean(90.0));
        let lift = go(MoveKind::Rapid, (10.0, -4.0, z), (10.0, -4.0, 40.0), lean(90.0));
        let ((solid, outline), t, path) = (bar(), tool(10.0), Toolpath::new(vec![feed, lift]));
        let grid = crate::stock_sim::Dexel::block(-5.0, -5.0, 25.0, 5.0, 20.0, 0.05).expect("fine grid");
        let cols = crate::stock_sim::Columns::of_grid(&grid);
        let stock = StandingStock { solid: Some(&solid.facets), outline: Some(&outline), facets: Some(&solid.facets), prior: Some(&cols) };
        let cx = VerifyContext { stock: Some(&outline), region: &outline, tool: &t, cutter: Some(Cutter::flat(&t)), mode: Mode::Area, stock_top_z: 20.0, clearance_z: 30.0, gouge_tol: 0.01, z_tol: 1e-3, ..Default::default() };
        let mut w = Vec::new();
        leaning_stack_hits(&path, &cx, &[], &leaning_stack_suspects(&path, &cx), &stock, &mut w);
        assert!(w.is_empty() || w == [Warning::RapidInStock { at: 1 }], "scrape={scrape}: {w:?}");
        !w.is_empty()
    };
    assert!(!run(0.18), "0.18 mm scrape should stay clear");
    assert!(run(0.23), "0.23 mm scrape should be named (SCRAPE = 0.2 mm)");
}

/// #10091 point 2: on a 1 in (25.4 mm) bull nose (R 1/8 = 3.175 mm) leaning 65 deg
/// and cutting up to 4.1 mm deep, the lift scrape that stays silent never exceeds
/// 0.26 mm (SCRAPE 0.2 mm plus lattice slack), and 0.26 mm is flagged as `RapidInStock`.
#[test]
fn bull_lift_silent_scrape_stays_within_026_mm() {
    let r = 12.7_f64;
    let t = ToolGeom { radius: r, nose_radius: 3.175, flute_len: 25.4, shank_radius: 6.35, shank_len: 40.0, holder_radius: 12.7, holder_len: 25.0 };
    let real = Cutter { corner_r: 3.175, tip_angle: 0.0, ..Cutter::flat(&t) };
    let p = Point2::new;
    let ring = Loop::new(vec![p(-40.0, -40.0), p(40.0, -40.0), p(40.0, 40.0), p(-40.0, 40.0)]).expect("loop");
    let (solid, outline) = (cube(Point3::new(-40.0, -40.0, 0.0), Point3::new(40.0, 40.0, 20.0)), Region::new(vec![ring]).expect("region"));
    let stock = StandingStock { solid: Some(&solid.facets), outline: Some(&outline), facets: Some(&solid.facets), prior: None };
    let cx = VerifyContext { stock: Some(&outline), region: &outline, tool: &t, cutter: Some(real), mode: Mode::Area, stock_top_z: 20.0, clearance_z: 40.0, gouge_tol: 0.01, z_tol: 1e-3, ..Default::default() };
    let run = |deep: f64| {
        let feed = go(MoveKind::Feed, (-20.0, 0.0, 20.0 - deep), (10.0, 0.0, 20.0 - deep), lean(65.0));
        let lift = go(MoveKind::Rapid, (10.0, 0.0, 20.0 - deep), (10.0, 0.0, 60.0), lean(65.0));
        let path = Toolpath::new(vec![feed, lift]);
        let mut w = Vec::new();
        leaning_stack_hits(&path, &cx, &[], &leaning_stack_suspects(&path, &cx), &stock, &mut w);
        assert!(w.is_empty() || w == [Warning::RapidInStock { at: 1 }], "deep={deep:.3}: {w:?}");
        !w.is_empty()
    };
    let mut max_silent = 0.0_f64;
    let mut first_hit = None;
    for step in 1..=60 {
        let scrape = f64::from(step) * 0.01;
        let deep = (r * r - (r - scrape) * (r - scrape)).sqrt();
        if run(deep) {
            first_hit.get_or_insert(scrape);
        } else {
            max_silent = scrape;
        }
    }
    assert!(
        max_silent <= 0.26,
        "max silent scrape {max_silent:.3} mm exceeds 0.26 mm (first hit at {first_hit:?})"
    );
    assert!(
        first_hit.is_some_and(|s| s <= 0.27),
        "expected first RapidInStock hit at <= 0.27 mm, got {first_hit:?} (max silent {max_silent:.3} mm)"
    );
    // Also verify the 4.1 mm deep cut cited in #10091 point 2 is flagged on the lift.
    assert!(run(4.1), "4.1 mm deep leaning bull lift must report RapidInStock on move 1");
}
