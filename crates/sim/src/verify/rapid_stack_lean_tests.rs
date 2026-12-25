//! Tests of law (d7) (#9056): the shank and the holder on a leaning rapid; our own fixtures.

use super::*;
use crate::geo2d::{Loop, Region};
use crate::geometry::{Mesh, cube};
use crate::stock_sim::{Columns, Dexel};
use crate::tools::ToolGeom;
use crate::verify::verify;

/// A 6 mm cutter with a holder of `holder_d` from 12 mm over the tip.
fn tool(holder_d: f64) -> ToolGeom {
    ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 8.0, shank_radius: 3.0, shank_len: 4.0, holder_radius: holder_d / 2.0, holder_len: 25.0 }
}

/// The issue's block: 100 x 100, its top at Z 30, and its outline.
fn block() -> (Mesh, Region) {
    let solid = cube(Point3::new(-50.0, -50.0, 0.0), Point3::new(50.0, 50.0, 30.0));
    let corner = |x: f64, y: f64| Point2::new(x, y);
    let ring = Loop::new(vec![corner(-50.0, -50.0), corner(50.0, -50.0), corner(50.0, 50.0), corner(-50.0, 50.0)]).expect("loop");
    (solid, Region::new(vec![ring]).expect("region"))
}

/// The axis `deg` off the upright, toward +Y.
fn lean(deg: f64) -> Option<[f64; 3]> {
    Some([0.0, deg.to_radians().sin(), deg.to_radians().cos()])
}

fn go(kind: MoveKind, from: (f64, f64, f64), to: (f64, f64, f64), axis: Option<[f64; 3]>) -> Move {
    let p = |(x, y, z): (f64, f64, f64)| Point3::new(x, y, z);
    Move { rotary: None, kind, from: p(from), to: p(to), feed: None, arc: None, axis }
}

/// The issue's rapid: 40 mm along X at `z`, through the middle of the block.
fn hop(z: f64, axis: Option<[f64; 3]>) -> Move {
    go(MoveKind::Rapid, (-20.0, 0.0, z), (20.0, 0.0, z), axis)
}

/// The findings of `verify` and of this law after it.
fn judged(moves: Vec<Move>, tool: &ToolGeom, mode: Mode, prior: Option<&Dexel>) -> Vec<Warning> {
    let (solid, outline) = block();
    let path = Toolpath::new(moves);
    let cx = VerifyContext { stock: Some(&outline), region: &outline, tool, mode, stock_top_z: 30.0, clearance_z: 50.0, gouge_tol: 0.01, z_tol: 1e-3, ..Default::default() };
    let columns = prior.map(Columns::of_grid);
    let stock = StandingStock { solid: Some(&solid.facets), outline: Some(&outline), prior: columns.as_ref() };
    let mut w: Vec<Warning> = verify(&path, &cx).into_iter().filter(|w| matches!(w, Warning::RapidInStock { .. } | Warning::ShankHit { .. })).collect();
    leaning_stack_hits(&path, &cx, &[], &leaning_stack_suspects(&path, &cx), &stock, &mut w);
    w
}

fn one(m: Move, holder_d: f64) -> Vec<Warning> {
    judged(vec![m], &tool(holder_d), Mode::Boundary, None)
}

fn hit(at: usize) -> Vec<Warning> {
    vec![Warning::ShankHit { at, part: false, point: None, short_mm: 0.0 }]
}

/// The block on a grid, each column of `cut` lowered to Z 5.
fn grid(cut: impl Fn(Point2) -> bool) -> Dexel {
    let mut d = Dexel::block(-50.0, -50.0, 50.0, 50.0, 30.0, 0.5).expect("block");
    for k in 0..d.nx * d.ny {
        if cut(d.center(k % d.nx, k / d.nx)) {
            d.lower(k, 5.0);
        }
    }
    d
}

/// The table of the issue. The holder's lowest point is
/// `tip + 12 cos - R sin`: 21.8, 25.6, 19.8, 32.4 and 30.8.
#[test]
fn the_rows_of_the_issue() {
    assert_eq!(one(hop(31.0, lean(45.0)), 50.0), hit(0), "8.2 mm in the block");
    assert_eq!(one(hop(31.0, lean(30.0)), 63.0), hit(0), "4.4 mm in the block");
    assert_eq!(one(hop(29.0, lean(45.0)), 50.0), vec![Warning::RapidInStock { at: 0 }], "the tip's own law, one word");
    assert_eq!(one(hop(31.0, lean(45.0)), 20.0), vec![], "a small holder rides over");
    assert_eq!(one(hop(40.0, lean(45.0)), 50.0), vec![], "a high rapid rides over");
}

/// The boundary in Z: the holder's low rim is 9.192 mm under the tip.
#[test]
fn the_low_rim_decides_not_the_tip() {
    assert_eq!(one(hop(39.1, lean(45.0)), 50.0), hit(0), "0.09 mm under the top");
    assert_eq!(one(hop(39.3, lean(45.0)), 50.0), vec![], "0.1 mm over it");
}

/// A tip beside the block has no column under it. The holder over the edge does.
#[test]
fn a_tip_beside_the_block_is_read_too() {
    let beside = |y: f64, toward: f64| go(MoveKind::Rapid, (-20.0, y, 10.0), (20.0, y, 10.0), lean(toward));
    assert_eq!(one(beside(-60.0, 45.0), 50.0), hit(0), "leaning over the block");
    assert_eq!(one(beside(-60.0, -45.0), 50.0), vec![], "leaning away from it");
}

/// Without a solid the outline says where the raw stock stands, to its cap.
#[test]
fn without_a_solid_the_outline_bounds_the_block() {
    let (_, outline) = block();
    let t = tool(50.0);
    let named = |toward: f64| {
        let path = Toolpath::new(vec![go(MoveKind::Rapid, (-20.0, -60.0, 10.0), (20.0, -60.0, 10.0), lean(toward))]);
        let cx = VerifyContext { region: &outline, tool: &t, mode: Mode::Boundary, stock_top_z: 30.0, gouge_tol: 0.01, z_tol: 1e-3, ..Default::default() };
        let stock = StandingStock { solid: None, outline: Some(&outline), prior: None };
        let mut w = Vec::new();
        leaning_stack_hits(&path, &cx, &[], &leaning_stack_suspects(&path, &cx), &stock, &mut w);
        w
    };
    assert_eq!(named(45.0), hit(0), "leaning over the block");
    assert_eq!(named(-45.0), vec![], "leaning away from it");
}

#[test]
fn what_the_program_ahead_cut_is_air() {
    let rapid = || vec![hop(31.0, lean(45.0))];
    let ahead = |d: &Dexel| judged(rapid(), &tool(50.0), Mode::Boundary, Some(d));
    assert_eq!(ahead(&grid(|_| false)), hit(0), "nothing cut there");
    assert_eq!(ahead(&grid(|_| true)), vec![], "the whole block cut down");
    assert_eq!(ahead(&grid(|c| c.x < 0.0)), hit(0), "a half of it still stands");
}

/// This path mills the ground under the whole tool, then leans over it.
#[test]
fn what_this_path_cut_before_the_rapid_is_air() {
    let own = || -> Vec<Move> {
        (0..=50).map(|k| -50.0 + 2.0 * f64::from(k)).map(|y| go(MoveKind::Feed, (-50.0, y, 5.0), (50.0, y, 5.0), None)).collect()
    };
    // The long shank keeps the holder of the feeds over the block.
    let t = ToolGeom { flute_len: 30.0, ..tool(50.0) };
    let named = |moves: Vec<Move>| judged(moves, &t, Mode::Boundary, None);
    // Holder from 34 mm: low rim at tip + 34 cos 60 - 25 sin 60 = tip - 4.65.
    let rapid = || hop(31.0, lean(60.0));
    assert_eq!(named(vec![rapid()]), hit(0), "raw ground");
    let mut after = own();
    after.push(rapid());
    assert_eq!(named(after), vec![], "the ground is cut");
    let mut before = vec![rapid()];
    before.extend(own());
    assert_eq!(named(before), hit(0), "a later cut is no alibi");
}

/// The pose is modal and turns on the move: each case leans somewhere on it.
#[test]
fn a_held_pose_and_a_turn_are_read() {
    let up = Some([0.0, 0.0, 1.0]);
    let high = go(MoveKind::Rapid, (-20.0, 0.0, 60.0), (-20.0, 0.0, 60.0), lean(45.0));
    assert_eq!(judged(vec![high, hop(31.0, None)], &tool(50.0), Mode::Boundary, None), hit(1), "a held pose");
    assert_eq!(judged(vec![high, hop(31.0, up)], &tool(50.0), Mode::Boundary, None), hit(1), "leaves the lean");
    let start = go(MoveKind::Rapid, (-20.0, 0.0, 60.0), (-20.0, 0.0, 60.0), lean(-50.0));
    assert_eq!(judged(vec![start, hop(36.0, lean(50.0))], &tool(50.0), Mode::Boundary, None), hit(1), "between two leans");
}

/// Down through the block is a hit in any direction, and a run back up the
/// tool's own axis is not read.
#[test]
fn a_run_up_the_own_axis_is_not_read_and_one_down_it_is() {
    let s = 45f64.to_radians().sin();
    let (low, high) = ((0.0, 0.0, 31.0), (0.0, 40.0 * s, 31.0 + 40.0 * s));
    assert_eq!(one(go(MoveKind::Rapid, high, low, lean(45.0)), 50.0), hit(0));
    assert_eq!(one(go(MoveKind::Rapid, low, high, lean(45.0)), 50.0), vec![]);
    assert_eq!(one(go(MoveKind::Rapid, low, (0.0, 0.0, 80.0), lean(45.0)), 50.0), hit(0), "straight up is across the lean");
}

/// The part hangs over the whole holder: that column reads as stock to the
/// top, and the solid law owns the part.
#[test]
fn air_under_an_overhang_of_the_part_is_not_stock() {
    let (solid, outline) = block();
    let roof = cube(Point3::new(-50.0, -50.0, 28.0), Point3::new(50.0, 50.0, 30.0));
    let slim = ToolGeom { holder_len: 5.0, ..tool(20.0) };
    let path = Toolpath::new(vec![go(MoveKind::Rapid, (-5.0, 0.0, 2.0), (5.0, 0.0, 2.0), lean(45.0))]);
    let named = |model: Option<&[Triangle]>| {
        let cx = VerifyContext { stock: Some(&outline), region: &outline, model, tool: &slim, mode: Mode::Envelope, stock_top_z: 30.0, gouge_tol: 0.01, z_tol: 1e-3, ..Default::default() };
        let stock = StandingStock { solid: Some(&solid.facets), outline: Some(&outline), prior: None };
        let mut w = Vec::new();
        leaning_stack_hits(&path, &cx, &[], &leaning_stack_suspects(&path, &cx), &stock, &mut w);
        w
    };
    assert_eq!(named(Some(&roof.facets)), vec![], "under the roof");
    assert_eq!(named(None), hit(0), "no part over it");
}

#[test]
fn what_can_not_be_read_is_named() {
    assert_eq!(one(hop(31.0, Some([0.0, f64::NAN, 1.0])), 50.0).last(), hit(0).last(), "a pose that is no direction");
    // 12 m: the walk's 4096 poses stand 2.9 mm apart, the rim 2.4 mm over the top.
    let far = |z: f64| go(MoveKind::Rapid, (-6000.0, 0.0, z), (6000.0, 0.0, z), lean(45.0));
    assert_eq!(one(far(31.0), 20.0), hit(0), "the poses are too far apart to tell");
    assert_eq!(one(far(32.0), 20.0), vec![], "clear by more than that");
}

#[test]
fn feeds_upright_rapids_and_other_laws_modes_are_not_read() {
    let path = |m: Move| Toolpath::new(vec![m]);
    let (_, outline) = block();
    let t = tool(50.0);
    let of = |m: Move, mode: Mode| {
        let cx = VerifyContext { stock: Some(&outline), region: &outline, tool: &t, mode, stock_top_z: 30.0, z_tol: 1e-3, ..Default::default() };
        leaning_stack_suspects(&path(m), &cx)
    };
    let feed = Move { kind: MoveKind::Feed, ..hop(31.0, lean(45.0)) };
    assert_eq!(of(feed, Mode::Boundary), Vec::<usize>::new());
    for upright in [None, Some([0.0, 0.0, 1.0])] {
        assert_eq!(of(hop(10.0, upright), Mode::Boundary), Vec::<usize>::new());
    }
    for mode in [Mode::Undercut, Mode::Radial, Mode::Rotary, Mode::Revolve] {
        assert_eq!(of(hop(31.0, lean(45.0)), mode), Vec::<usize>::new(), "{mode:?}");
    }
    assert_eq!(of(hop(31.0, lean(45.0)), Mode::Envelope), vec![0]);
}
