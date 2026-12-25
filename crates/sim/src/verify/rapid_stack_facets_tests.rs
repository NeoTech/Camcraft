//! Tests of law (d6)'s reading of the raw stock's facets in a cell (#9059); our own fixtures.

use super::*;
use crate::geo2d::Loop;
use crate::geometry::{cube, Mesh, Point3};
use crate::stock_sim::Dexel;
use crate::tools::ToolGeom;

/// A 6 mm cutter with a 20 mm holder from 12 mm up.
const TOOL: ToolGeom = ToolGeom {
    radius: 3.0,
    nose_radius: 0.0,
    flute_len: 8.0,
    shank_radius: 3.0,
    shank_len: 4.0,
    holder_radius: 10.0,
    holder_len: 25.0,
};

fn go(kind: MoveKind, from: (f64, f64, f64), to: (f64, f64, f64)) -> Move {
    let p = |(x, y, z): (f64, f64, f64)| Point3::new(x, y, z);
    Move { rotary: None, kind, from: p(from), to: p(to), feed: None, arc: None, axis: None }
}

/// The findings on `moves` over `solid`, whose plan is X-17..17, Y-20..20.
fn judged(solid: &Mesh, moves: Vec<Move>, prior: Option<&Dexel>) -> Vec<Warning> {
    let ring = Loop::new([(-17.0, -20.0), (17.0, -20.0), (17.0, 20.0), (-17.0, 20.0)].map(|(x, y)| Point2::new(x, y)).to_vec()).expect("loop");
    let outline = Region::new(vec![ring]).expect("region");
    let path = Toolpath::new(moves);
    let cx = VerifyContext {
        stock: Some(&outline),
        tool: &TOOL,
        mode: Mode::Boundary,
        stock_top_z: 30.0,
        clearance_z: 50.0,
        gouge_tol: 0.01,
        z_tol: 1e-3,
        ..Default::default()
    };
    let columns = prior.map(Columns::of_grid);
    let stock = StandingStock { solid: Some(&solid.facets), outline: Some(&outline), prior: columns.as_ref() };
    let mut w = Vec::new();
    rapid_stack_hits(&path, &cx, &[], &rapid_stack_suspects(&path, &cx, Some(&solid.facets)), &stock, &mut w);
    w
}

fn hit(at: usize) -> Vec<Warning> {
    vec![Warning::ShankHit { at, part: false, point: None, short_mm: 0.0 }]
}

/// The block with a step at X0: Z30 on the side X < 0, Z`low` on the other.
fn stepped(low: f64) -> Mesh {
    let profile = [(0.0, low), (0.0, 30.0), (-17.0, 30.0), (-17.0, 0.0), (17.0, 0.0), (17.0, low)];
    let at = |i: usize, y: f64| Point3::new(profile[i % 6].0, y, profile[i % 6].1);
    let (front, back) = (-20.0, 20.0);
    let mut facets = Vec::new();
    for i in 0..6 {
        facets.push(Triangle::new(at(i, front), at(i + 1, back), at(i + 1, front)));
        facets.push(Triangle::new(at(i, front), at(i, back), at(i + 1, back)));
    }
    // The inner corner sees the whole profile: a fan from it.
    for i in 1..5 {
        facets.push(Triangle::new(at(0, front), at(i, front), at(i + 1, front)));
        facets.push(Triangle::new(at(0, back), at(i + 1, back), at(i, back)));
    }
    let mesh = Mesh::from_facets(facets);
    assert!(closed_shell(&mesh.facets), "a closed shell, or the test proves nothing");
    mesh
}

/// F2: the path cuts the high side to Z10 and hops with the holder at Z22.5
/// over the two sides. The low side stands under the holder and is not cut.
#[test]
fn a_step_under_the_holder_has_its_own_height() {
    let hop = go(MoveKind::Rapid, (-30.0, 24.0, 10.5), (30.0, 24.0, 10.5));
    let run = |low: f64, cut_to: Option<f64>| {
        let rows = |x: f64| (0..5).map(move |k| 13.0 + 2.0 * f64::from(k)).map(move |y| go(MoveKind::Feed, (-20.0, y, 10.0), (x, y, 10.0)));
        let mut moves: Vec<Move> = cut_to.into_iter().flat_map(rows).collect();
        let at = moves.len();
        moves.push(hop);
        (judged(&stepped(low), moves, None), at)
    };
    assert_eq!(run(10.0, Some(0.0)).0, vec![], "the high side is cut, the low side is under the holder");
    assert_eq!(run(22.4, Some(0.0)).0, vec![], "0.1 mm under the holder");
    for (what, low, cut_to) in [("a low side in the holder", 22.6, Some(0.0)), ("nothing cut", 10.0, None), ("a strip of the high side left", 10.0, Some(-8.0))] {
        let (warns, at) = run(low, cut_to);
        assert_eq!(warns, hit(at), "{what}");
    }
}

/// F3: a grid of 0.75 mm goes 0.5 mm past the block. The program ahead cut the
/// side X < 0, where the holder is over the edge, and the hop passes the corner
/// that stands by `air`.
#[test]
fn a_cell_past_the_edge_of_the_block_ends_at_the_edge() {
    let hop = |air: f64| {
        let turn = 0.01_f64;
        let at = |t: f64| (17.0 - turn.sin() * (10.0 + air) + t * turn.cos(), 20.0 + turn.cos() * (10.0 + air) + t * turn.sin(), 12.0);
        go(MoveKind::Rapid, at(-50.0), at(20.0))
    };
    let block = cube(Point3::new(-17.0, -20.0, 0.0), Point3::new(17.0, 20.0, 30.0));
    for cell in [0.75, 0.375] {
        let mut d = Dexel::block(-17.0, -20.0, 17.0, 20.0, 30.0, cell).expect("block");
        for k in 0..d.nx * d.ny {
            if d.center(k % d.nx, k / d.nx).x < 0.0 {
                d.lower(k, 10.0);
            }
        }
        let run = |air: f64, d: Option<&Dexel>| judged(&block, vec![hop(air)], d);
        assert_eq!(run(0.187, None), hit(0), "nothing ahead: the holder is over the side X < 0");
        assert_eq!(run(0.187, Some(&d)), vec![], "0.187 mm of air, cell {cell}");
        assert_eq!(run(-0.05, Some(&d)), hit(0), "0.05 mm in the corner, cell {cell}");
    }
}

/// Many hops over the stepped block after random cuts of the same path, against
/// a dense sample of what stands. Stock that is a cell or more inside the holder
/// is always named, and a hop with no stock near the holder never is.
#[test]
fn what_stands_in_the_holder_is_named_and_what_is_cut_is_not() {
    let mut seed = 9059_u64;
    let mut random = |lo: f64, hi: f64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        lo + (hi - lo) * ((seed >> 33) as f64 / f64::from(1_u32 << 31))
    };
    let (mut named, mut clear) = (0, 0);
    for case in 0..400 {
        let low = if random(0.0, 1.0) < 0.5 { 10.0 } else { 25.0 };
        let mut moves: Vec<Move> = Vec::new();
        for _ in 0..(random(0.0, 9.0) as usize) {
            let y = random(8.0, 22.0);
            let (x0, x1) = (random(-22.0, 0.0), random(0.0, 22.0));
            moves.push(go(MoveKind::Feed, (x0, y, 10.0), (x1, y + random(-2.0, 2.0), 10.0)));
        }
        let hop = go(MoveKind::Rapid, (random(-32.0, -5.0), random(21.0, 32.0), 10.5), (random(5.0, 32.0), random(21.0, 32.0), 10.5));
        let flat = |m: &Move| (Point2::new(m.from.x, m.from.y), Point2::new(m.to.x, m.to.y));
        let cuts: Vec<_> = moves.iter().map(flat).collect();
        let (a, b) = flat(&hop);
        // What stands over the holder's bottom, with `slack` more of it on each side.
        let stands = |slack: f64| {
            let reach = 10.0 + slack;
            let right = if low > 22.5 { 17.0 + slack } else { slack };
            (0..=360).flat_map(|i| (0..=130).map(move |j| (i, j))).any(|(i, j)| {
                let q = Point2::new(-18.0 + 0.1 * f64::from(i), 9.0 + 0.1 * f64::from(j));
                q.x >= -17.0 - slack
                    && q.x <= right
                    && q.y <= 20.0 + slack
                    && dist2_seg(q, a, b) <= reach * reach
                    && cuts.iter().all(|&(u, v)| dist2_seg(q, u, v) > (3.0 - slack) * (3.0 - slack))
            })
        };
        let (deep, near) = (stands(-0.55), stands(0.1));
        let at = moves.len();
        moves.push(hop);
        let warns = judged(&stepped(low), moves, None);
        if deep {
            named += 1;
            assert_eq!(warns, hit(at), "case {case}: stock stands in the holder");
        }
        if !near {
            clear += 1;
            assert_eq!(warns, vec![], "case {case}: nothing stands near the holder");
        }
    }
    assert!(named > 50 && clear > 50, "the cases show the two results: {named} named, {clear} clear");
}

/// Against a dense sample of the part:the nearest point is on the part, and no
/// other is nearer.
#[test]
fn the_nearest_point_of_a_part_is_on_it() {
    let part = [(0.0, 0.0), (1.0, 0.2), (0.7, 0.9)].map(|(x, y)| Point2::new(x, y));
    let point = |u: f64, v: f64| Point2::new(part[0].x + u * (part[1].x - part[0].x) + v * (part[2].x - part[0].x), part[0].y + u * (part[1].y - part[0].y) + v * (part[2].y - part[0].y));
    let sample: Vec<Point2> = (0..=100).flat_map(|i| (0..=100 - i).map(move |j| (f64::from(i) / 100.0, f64::from(j) / 100.0))).map(|(u, v)| point(u, v)).collect();
    for k in 0..360 {
        let turn = f64::from(k) * std::f64::consts::TAU / 360.0;
        for (away, len) in [(0.0, 3.0), (0.3, 0.2), (0.9, 0.4), (2.0, 5.0)] {
            let foot = Point2::new(0.5 + away * turn.sin(), 0.4 - away * turn.cos());
            let end = |t: f64| Point2::new(foot.x + t * turn.cos(), foot.y + t * turn.sin());
            let (a, b) = (end(-0.4 * len), end(len));
            let truth = sample.iter().map(|p| dist2_seg(*p, a, b)).fold(f64::INFINITY, f64::min).sqrt();
            for ring in [part.to_vec(), part.iter().rev().copied().collect()] {
                let q = facets::nearest_of(&ring, a, b).expect("a part with points");
                assert!(facets::holds(&ring, q), "on the part at {k}, {away}");
                let found = dist2_seg(q, a, b).sqrt();
                assert!(found <= truth + 1e-9 && found >= truth - 0.02, "{found} against {truth} at {k}, {away}");
            }
        }
    }
}
