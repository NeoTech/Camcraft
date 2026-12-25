//! Tests of law (d6) (#9001): the shank and the holder on a lateral rapid; our own fixtures.

use super::*;
use crate::geo2d::Loop;
use crate::geometry::{Mesh, Point3, cube};
use crate::stock_sim::Dexel;
use crate::tools::ToolGeom;

/// A 6 mm cutter: 8 mm of flute, 4 mm of shank, a 20 mm holder from 12 mm up.
const TOOL: ToolGeom = ToolGeom {
    radius: 3.0,
    nose_radius: 0.0,
    flute_len: 8.0,
    shank_radius: 3.0,
    shank_len: 4.0,
    holder_radius: 10.0,
    holder_len: 25.0,
};

/// The block X-17..17, Y-20..20, Z0..30, and its outline.
fn block() -> (Mesh, Region) {
    let solid = cube(Point3::new(-17.0, -20.0, 0.0), Point3::new(17.0, 20.0, 30.0));
    let corner = |x: f64, y: f64| Point2::new(x, y);
    let ring = Loop::new(vec![corner(-17.0, -20.0), corner(17.0, -20.0), corner(17.0, 20.0), corner(-17.0, 20.0)]).expect("loop");
    (solid, Region::new(vec![ring]).expect("region"))
}

fn go(kind: MoveKind, from: (f64, f64, f64), to: (f64, f64, f64)) -> Move {
    let p = |(x, y, z): (f64, f64, f64)| Point3::new(x, y, z);
    Move { rotary: None, kind, from: p(from), to: p(to), feed: None, arc: None, axis: None }
}

/// A hop at `z` along `y`, X-30 to X30.
fn hop(y: f64, z: f64) -> Move {
    go(MoveKind::Rapid, (-30.0, y, z), (30.0, y, z))
}

/// The findings on `moves` over the block, with `prior` ahead of them.
fn judged(moves: Vec<Move>, mode: Mode, solid_known: bool, prior: Option<&Dexel>) -> Vec<Warning> {
    judged_with(&TOOL, moves, mode, solid_known, prior)
}

fn judged_with(tool: &ToolGeom, moves: Vec<Move>, mode: Mode, solid_known: bool, prior: Option<&Dexel>) -> Vec<Warning> {
    let (solid, outline) = block();
    let path = Toolpath::new(moves);
    let cx = VerifyContext { stock: Some(&outline), tool, mode, stock_top_z: 30.0, clearance_z: 50.0, gouge_tol: 0.01, z_tol: 1e-3, ..Default::default() };
    let facets = solid_known.then_some(&solid.facets[..]);
    let columns = prior.map(Columns::of_grid);
    let stock = StandingStock { solid: facets, outline: Some(&outline), prior: columns.as_ref() };
    let mut w = Vec::new();
    rapid_stack_hits(&path, &cx, &[], &rapid_stack_suspects(&path, &cx, facets), &stock, &mut w);
    w
}

fn hit(at: usize) -> Vec<Warning> {
    vec![Warning::ShankHit { at, part: false, point: None, short_mm: 0.0 }]
}

/// The block on a grid, each column of `cut` lowered to Z 10.
fn grid(cell: f64, cut: impl Fn(Point2) -> bool) -> Dexel {
    let mut d = Dexel::block(-17.0, -20.0, 17.0, 20.0, 30.0, cell).expect("block");
    for k in 0..d.nx * d.ny {
        if cut(d.center(k % d.nx, k / d.nx)) {
            d.lower(k, 10.0);
        }
    }
    d
}

#[test]
fn a_holder_over_the_edge_is_a_hit_and_beside_it_is_air() {
    let raw = |y: f64, z: f64| judged(vec![hop(y, z)], Mode::Boundary, true, None);
    assert_eq!(raw(24.0, 12.0), hit(0), "6 mm into the block");
    assert_eq!(raw(29.9, 12.0), hit(0), "0.1 mm into the block");
    assert_eq!(raw(30.1, 12.0), vec![], "0.1 mm clear of it");
    assert_eq!(raw(24.0, 18.0), vec![], "the holder's bottom at the stock top");
    assert_eq!(raw(24.0, 17.9), hit(0), "0.1 mm under it");
}

/// An unknown chord proves no air, and its outline still bounds the block.
#[test]
fn a_stock_with_no_known_solid_is_read_by_its_outline() {
    let raw = |y: f64| judged(vec![hop(y, 12.0)], Mode::Boundary, false, None);
    assert_eq!(raw(24.0), hit(0));
    assert_eq!(raw(32.0), vec![]);
}

#[test]
fn what_the_program_ahead_cut_is_air() {
    let ahead = |d: &Dexel| judged(vec![hop(24.0, 12.0)], Mode::Boundary, true, Some(d));
    assert_eq!(ahead(&grid(0.375, |_| false)), hit(0), "nothing cut there");
    assert_eq!(ahead(&grid(0.375, |c| c.y > 13.0)), vec![], "the edge cut down");
    assert_eq!(ahead(&grid(0.375, |c| c.y > 13.0 && c.x < 10.0)), hit(0), "a part of it still stands");
    // 0.5 mm of air beside the block, on a grid coarser than that.
    assert_eq!(judged(vec![hop(30.5, 12.0)], Mode::Boundary, true, Some(&grid(1.0, |_| false))), vec![]);
}

/// #9049: one cell stands, and a sloped trace takes the holder over one of
/// its corners by less than the point nearest to the centre can show.
#[test]
fn a_cell_whose_corner_alone_is_under_the_holder_is_a_hit() {
    let far = |c: Point2| (c.x - 0.5).hypot(c.y - 0.5) > 0.6;
    let d = grid(1.0, far);
    let left: Vec<Point2> = (0..d.nx * d.ny).map(|k| d.center(k % d.nx, k / d.nx)).filter(|c| !far(*c)).collect();
    assert_eq!(left.len(), 1, "one cell stands: {left:?}");
    let (c, half) = (left[0], d.cell * 0.5);
    // The band is read at 9.99 mm. The trace passes the corner at `off`.
    let hop_off = |sx: f64, sy: f64, off: f64| {
        let s = 0.025_f64;
        let k = (1.0 - s * s).sqrt();
        let q = Point2::new(c.x + sx * (half + off * s), c.y + sy * (half + off * k));
        let end = |t: f64| (q.x - sx * t * k, q.y + sy * t * s, 12.0);
        go(MoveKind::Rapid, end(-40.0), end(40.0))
    };
    for (sx, sy) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        let at = |off: f64| judged(vec![hop_off(sx, sy, off)], Mode::Boundary, true, Some(&d));
        assert_eq!(at(9.987), hit(0), "0.003 mm over the corner ({sx}, {sy})");
        assert_eq!(at(9.991), vec![], "0.001 mm clear of the corner ({sx}, {sy})");
    }
}

/// #9049: against a dense sample of the cell's rim, on many traces: a cell in
/// reach is never dropped, and the point that answers is in the cell.
#[test]
fn a_cell_in_reach_is_never_dropped() {
    let (c, half) = (Point2::new(3.0, -2.0), 0.5);
    let rim: Vec<Point2> = (0..=200)
        .map(|i| f64::from(i) / 200.0 * 2.0 * half - half)
        .flat_map(|v| [(v, -half), (v, half), (-half, v), (half, v)])
        .map(|(x, y)| Point2::new(c.x + x, c.y + y))
        .collect();
    for k in 0..720 {
        let turn = f64::from(k) * std::f64::consts::TAU / 720.0;
        for (away, len) in [(2.0, 0.3), (4.0, 1.0), (8.0, 30.0)] {
            let foot = Point2::new(c.x + away * turn.sin(), c.y - away * turn.cos());
            let end = |t: f64| Point2::new(foot.x + t * turn.cos(), foot.y + t * turn.sin());
            let (a, b) = (end(-0.4 * len), end(len));
            let truth = rim.iter().map(|p| dist2_seg(*p, a, b)).fold(f64::INFINITY, f64::min).sqrt();
            let p = reached(c, half, (a, b), truth + 1e-9).expect("a cell in reach");
            assert!((p.x - c.x).abs() <= half + 1e-12 && (p.y - c.y).abs() <= half + 1e-12, "in the cell at {k}, {away}");
            assert!(reached(c, half, (a, b), truth - 0.01).is_none(), "clear of the cell at {k}, {away}");
        }
    }
}

/// The two halves of the strip under the holder: one cut ahead, one by this
/// path. Neither reading alone clears the rapid.
#[test]
fn the_cuts_of_this_path_and_of_the_program_ahead_clear_a_rapid_together() {
    let own = |x0: f64| -> Vec<Move> {
        (0..5).map(|k| 13.0 + 2.0 * f64::from(k)).map(|y| go(MoveKind::Feed, (x0, y, 10.0), (20.0, y, 10.0))).collect()
    };
    let half = grid(0.375, |c| c.y > 13.0 && c.x < 0.0);
    let run = |mut moves: Vec<Move>, d: Option<&Dexel>| {
        let at = moves.len();
        moves.push(hop(24.0, 12.0));
        (judged(moves, Mode::Boundary, true, d), at)
    };
    assert_eq!(run(own(0.0), Some(&half)).0, vec![], "both halves are air");
    let (alone, at) = run(own(0.0), None);
    assert_eq!(alone, hit(at), "the other half is raw stock");
    assert_eq!(run(own(-20.0), None).0, vec![], "this path cut the whole strip");
    // A cut AFTER the rapid is no alibi.
    let mut late = vec![hop(24.0, 12.0)];
    late.extend(own(-20.0));
    assert_eq!(judged(late, Mode::Boundary, true, None), hit(0));
}

#[test]
fn a_rapid_that_another_law_named_gets_one_word() {
    let (solid, outline) = block();
    let path = Toolpath::new(vec![hop(24.0, 12.0)]);
    let cx = VerifyContext { stock: Some(&outline), tool: &TOOL, mode: Mode::Boundary, stock_top_z: 30.0, z_tol: 1e-3, ..Default::default() };
    let stock = StandingStock { solid: Some(&solid.facets), outline: None, prior: None };
    for named in [Warning::RapidInStock { at: 0 }, hit(0).remove(0)] {
        let mut w = vec![named];
        rapid_stack_hits(&path, &cx, &[], &[0], &stock, &mut w);
        assert_eq!(w, vec![named]);
    }
}

#[test]
fn feeds_vertical_and_leaning_rapids_and_other_laws_modes_are_not_read() {
    let feed = go(MoveKind::Feed, (-30.0, 24.0, 12.0), (30.0, 24.0, 12.0));
    let down = go(MoveKind::Rapid, (0.0, 24.0, 50.0), (0.0, 24.0, 12.0));
    let lean = Move { axis: Some([0.0, 0.5, 0.75_f64.sqrt()]), ..hop(24.0, 12.0) };
    for m in [feed, down, lean] {
        assert_eq!(judged(vec![m], Mode::Boundary, true, None), vec![]);
    }
    for mode in [Mode::Undercut, Mode::Radial, Mode::Rotary, Mode::Revolve] {
        assert_eq!(judged(vec![hop(24.0, 12.0)], mode, true, None), vec![], "{mode:?}");
    }
}

/// #9059: a nose radius alone does not make a turned path. A boring bar on a
/// mill is read; a ride on the nose centre (`Envelope`) is not.
#[test]
fn a_boring_bar_with_a_nose_radius_is_read_and_a_turning_ride_is_not() {
    for nose_radius in [0.0, 0.4, 2.0] {
        let bar = ToolGeom { nose_radius, ..TOOL };
        for (mode, named) in [(Mode::Boundary, true), (Mode::Area, true), (Mode::Envelope, nose_radius == 0.0), (Mode::Revolve, false)] {
            let expected = if named { hit(0) } else { vec![] };
            assert_eq!(judged_with(&bar, vec![hop(24.0, 12.0)], mode, true, None), expected, "{mode:?}, nose {nose_radius}");
            assert_eq!(judged_with(&bar, vec![hop(30.1, 12.0)], mode, true, None), vec![], "clear, {mode:?}, nose {nose_radius}");
        }
    }
}
