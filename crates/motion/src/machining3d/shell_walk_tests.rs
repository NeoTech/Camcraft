//! #10235: how a lifted shell's cuts go down, judged move by move. The shell
//! of these tests is a wall on the left (X under 0) whose tips stay on the
//! level plane, and a floor to the right of it whose tips lie one stepdown
//! lower: X 0 to 4 is the reach of the wall's roof (a tool of 4 mm).

use std::cell::Cell;

use super::super::shell::Field;
use super::super::{Entry3D, Pocket3DParams};
use super::*;
use crate::cl::{Move, Toolpath};
use crate::geo2d::{Loop, Region};
use crate::geometry::Triangle;

/// The level plane, its deepest tip, the material's top.
const PLANE: f64 = -2.0;
const DEEP: f64 = -4.0;

fn params() -> Pocket3DParams {
    Pocket3DParams {
        pass_start: Default::default(),
        tool_diameter: 4.0,
        stepover: 1.0,
        stock_to_leave: 0.0,
        clearance_z: 5.0,
        top_z: 0.0,
        bottom_z: -20.0,
        stepdown: 2.0,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        strategy: crate::machining2d::PocketStrategy::OffsetRings,
        retract_z: None,
        entry: Entry3D::Helix,
        helix_radius: 1.0,
        optimal_load: crate::load::DEFAULT_OPTIMAL_LOAD,
        links: crate::links::Links::ROUGH3D,
    }
}

fn rect(x0: f64, x1: f64, z: f64) -> [Triangle; 2] {
    let v = [(x0, -50.0), (x1, -50.0), (x1, 50.0), (x0, 50.0)].map(|(x, y)| Point3::new(x, y, z));
    [Triangle::new(v[0], v[1], v[2]), Triangle::new(v[0], v[2], v[3])]
}

/// Run `cuts` on that shell, the tool standing at `start`.
fn on_shell(p: &Pocket3DParams, start: Point3, cuts: impl FnOnce(&mut PathBuilder, &LevelCtx)) -> Toolpath {
    p.validate().expect("params");
    let facets = [rect(-50.0, 0.0, 0.0), rect(0.0, 200.0, -30.0)].concat();
    let field = Field::new(&facets).expect("field");
    let corners = [(-50.0, -50.0), (200.0, -50.0), (200.0, 50.0), (-50.0, 50.0)].map(|(x, y)| Point2::new(x, y));
    let cen = Region::new(vec![Loop::new(corners.to_vec()).expect("loop")]).expect("region");
    let lvl = LevelCtx {
        cen: &cen,
        passes: &[],
        z: PLANE,
        hop_z: 2.0,
        p,
        field: Some(&field),
        rest: None,
        rest_whole: false,
        now: None,
        tz: 5.0,
        kept: false,
        settle: Cell::new(0.0),
        arcs: None,
        feed_scales: &[],
        active_feed_scale: Cell::new(1.0),
    };
    let mut b = PathBuilder::new(start);
    cuts(&mut b, &lvl);
    b.finish()
}

fn pt(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn slope(m: &Move) -> f64 {
    let run = (m.to.x - m.from.x).hypot(m.to.y - m.from.y);
    (m.from.z - m.to.z).atan2(run).to_degrees()
}

/// The feeds that go down steeper than `deg`, each read against the lowest
/// feed before it that ran over the same line: in that one's cut is air.
fn steep(t: &Toolpath, deg: f64) -> Vec<Move> {
    let on = |m: &Move, x: f64| (m.from.x.min(m.to.x) - 1e-9..=m.from.x.max(m.to.x) + 1e-9).contains(&x);
    let z_at = |m: &Move, x: f64| {
        let w = m.to.x - m.from.x;
        if w.abs() < 1e-12 { m.from.z.min(m.to.z) } else { m.from.z + (m.to.z - m.from.z) * (x - m.from.x) / w }
    };
    let feeds: Vec<&Move> = t.moves.iter().filter(|m| m.kind == MoveKind::Feed).collect();
    let cleared = |i: usize| {
        let m = feeds[i];
        [m.from, m.to].iter().all(|q| {
            feeds[..i].iter().any(|n| n.from.y == q.y && n.to.y == q.y && on(n, q.x) && z_at(n, q.x) <= q.z + 1e-9)
        })
    };
    (0..feeds.len()).filter(|&i| slope(feeds[i]) > deg + 1e-6 && !cleared(i)).map(|i| *feeds[i]).collect()
}

/// The lowest height the path feeds at over each of `xs`, on Y 0.
fn cut_at(t: &Toolpath, x: f64) -> f64 {
    let over = |m: &&Move| m.kind == MoveKind::Feed && m.from.y == 0.0 && m.to.y == 0.0 && m.from.x.min(m.to.x) <= x && m.from.x.max(m.to.x) >= x;
    t.moves.iter().filter(over).fold(f64::INFINITY, |z, m| {
        let w = m.to.x - m.from.x;
        z.min(if w == 0.0 { m.to.z } else { m.from.z + (m.to.z - m.from.z) * (x - m.from.x) / w })
    })
}

#[test]
fn a_pass_goes_down_at_the_ramp_angle_and_still_cuts_each_tip() {
    for (angle, limit) in [(0.0, 3.0), (3.0, 3.0), (12.0, 12.0)] {
        let mut p = params();
        p.links.approach.ramp_angle = angle;
        let t = on_shell(&p, Point3::new(-10.0, 0.0, PLANE), |b, lvl| walk(b, lvl, &[pt(100.0, 0.0)]));
        assert_eq!(steep(&t, limit), Vec::new(), "ramp angle {angle}");
        assert!(t.moves.iter().any(|m| slope(m) > limit - 0.01), "{angle}: it does ramp");
        assert!(t.moves.iter().all(|m| m.kind == MoveKind::Feed), "{angle}: it stays down");
        for x in [6.0, 10.0, 30.0, 60.0, 100.0] {
            assert!((cut_at(&t, x) - DEEP).abs() < 1e-9, "{angle}: X {x} is cut to its tip, not {}", cut_at(&t, x));
        }
        assert!(cut_at(&t, -5.0) >= PLANE - 1e-9, "nothing goes under the plane beside the wall");
        assert_eq!((t.moves.last().map(|m| m.to), t.notes.len()), (Some(Point3::new(100.0, 0.0, DEEP)), 0));
    }
}

#[test]
fn a_gentle_or_a_rising_pass_is_fed_as_before() {
    let p = params();
    let t = on_shell(&p, Point3::new(60.0, 0.0, DEEP), |b, lvl| walk(b, lvl, &[pt(-10.0, 0.0)]));
    assert_eq!(t.moves.len(), 35, "each chord once: {:?}", t.moves);
    let mut p = params();
    p.links.approach.ramp_angle = 50.0;
    let t = on_shell(&p, Point3::new(-10.0, 0.0, PLANE), |b, lvl| walk(b, lvl, &[pt(60.0, 0.0)]));
    assert_eq!(t.moves.len(), 35, "2 mm down over 2 mm is 45 degrees: {:?}", t.moves);
}

#[test]
fn a_link_arrives_high_and_the_pass_behind_it_takes_the_rest() {
    let t = on_shell(&params(), Point3::new(1.0, 5.0, PLANE), |b, lvl| {
        link(b, lvl, pt(20.0, 0.0), 0.0);
        assert!(b.at().z > DEEP + 0.5 && b.at().z < PLANE, "held to the angle: {:?}", b.at());
        walk(b, lvl, &[pt(90.0, 0.0)]);
    });
    assert!(steep(&t, 3.0).is_empty(), "{:?}", steep(&t, 3.0));
    for x in [20.0, 21.0, 50.0, 90.0] {
        assert!((cut_at(&t, x) - DEEP).abs() < 1e-9, "X {x}: {}", cut_at(&t, x));
    }
}

#[test]
fn a_descent_through_proved_air_stays_one_feed() {
    // Cuts at the deep tip on both sides of the line and on it, 1 mm apart.
    let t = on_shell(&params(), Point3::new(-12.0, -3.0, DEEP), |b, lvl| {
        for (k, y) in [-3.0, -2.0, -1.0, 0.0, 1.0, 2.0, 3.0].into_iter().enumerate() {
            let (x0, x1) = if k % 2 == 0 { (-12.0, 30.0) } else { (30.0, -12.0) };
            b.push(MoveKind::Feed, Point3::new(x0, y, DEEP), Some(1000.0));
            b.push(MoveKind::Feed, Point3::new(x1, y, DEEP), Some(1000.0));
        }
        b.push(MoveKind::Rapid, Point3::new(2.0, 0.0, 2.0), None);
        b.push(MoveKind::Plunge, Point3::new(2.0, 0.0, PLANE), Some(300.0));
        link(b, lvl, pt(8.0, 0.0), 0.0);
        assert_eq!(b.at().z, DEEP);
    });
    let last = &t.moves[t.moves.len() - 3..];
    assert!(slope(&last[1]) > 40.0 && last[1].to.z == DEEP, "{last:?}");
}

#[test]
fn a_sliver_beside_the_cut_is_no_air() {
    // The same cuts, but none on the +Y side: the tool's rim stands in stock.
    let t = on_shell(&params(), Point3::new(-12.0, -3.0, DEEP), |b, lvl| {
        for (k, y) in [-3.0, -2.0, -1.0].into_iter().enumerate() {
            let (x0, x1) = if k % 2 == 0 { (-12.0, 30.0) } else { (30.0, -12.0) };
            b.push(MoveKind::Feed, Point3::new(x0, y, DEEP), Some(1000.0));
            b.push(MoveKind::Feed, Point3::new(x1, y, DEEP), Some(1000.0));
        }
        b.push(MoveKind::Rapid, Point3::new(2.0, 0.0, 2.0), None);
        b.push(MoveKind::Plunge, Point3::new(2.0, 0.0, PLANE), Some(300.0));
        link(b, lvl, pt(8.0, 0.0), 0.0);
    });
    assert!(t.moves.last().is_some_and(|m| m.to.z > DEEP + 1.0), "held high: {:?}", t.moves.last());
}

/// Earlier feeds across the line at `x`: one up through every height, and one
/// flat on each height a leg can lie on (a flat feed meets only a flat one).
fn fence(b: &mut PathBuilder, x: f64) {
    let at = b.at();
    b.push(MoveKind::Rapid, Point3::new(x, -1.0, 2.0), None);
    b.push(MoveKind::Rapid, Point3::new(x, -1.0, DEEP - 1.0), None);
    b.push(MoveKind::Feed, Point3::new(x, 1.0, 0.0), Some(1000.0));
    for z in [PLANE, DEEP] {
        b.push(MoveKind::Rapid, Point3::new(x, 1.0, z), None);
        b.push(MoveKind::Feed, Point3::new(x, -1.0, z), Some(1000.0));
    }
    b.push(MoveKind::Rapid, Point3::new(x, -1.0, 2.0), None);
    b.push(MoveKind::Rapid, Point3::new(at.x, at.y, 2.0), None);
    b.push(MoveKind::Rapid, at, None);
}

#[test]
fn a_hop_stops_over_the_stock_and_the_pass_ramps_on_from_there() {
    let mut first = 0;
    let t = on_shell(&params(), Point3::new(10.0, 0.0, DEEP), |b, lvl| {
        fence(b, 11.0);
        first = b.moves().len();
        walk(b, lvl, &[pt(150.0, 0.0)]);
    });
    let new = &t.moves[first..];
    let down: Vec<&Move> = new.iter().filter(|m| m.kind == MoveKind::Plunge).collect();
    assert!(down.len() == 1 && down[0].to.z == 0.0, "one, and only down to the top of the stock: {down:?}");
    assert_eq!(steep(&Toolpath { moves: new.to_vec(), ..t.clone() }, 3.0), Vec::new());
    assert!((13..150).all(|x| (cut_at(&t, f64::from(x)) - DEEP).abs() < 1e-9), "the pass still gets its tips");
    assert!(!crate::machining2d::moves_cross_prior(new, &t.moves[..first]), "and crosses nothing");
}

#[test]
fn a_ramp_turns_before_an_earlier_feed_it_would_cross() {
    // The ramp from the wall needs 38 mm; the fence stands 20 mm out.
    let mut first = 0;
    let t = on_shell(&params(), Point3::new(1.0, 0.0, PLANE), |b, lvl| {
        fence(b, 21.0);
        first = b.moves().len();
        walk(b, lvl, &[pt(90.0, 0.0)]);
    });
    let new = &t.moves[first..];
    assert!(!crate::machining2d::moves_cross_prior(new, &t.moves[..first]));
    assert_eq!(steep(&Toolpath { moves: new.to_vec(), ..t.clone() }, 3.0), Vec::new());
    assert!((cut_at(&t, 10.0) - DEEP).abs() < 1e-9 && t.notes.is_empty(), "back and forth on this side of it: {:?}", t.notes);
}

#[test]
fn a_ramp_leg_keeps_the_maximum_ramp_length() {
    let mut p = params();
    p.links.approach.ramp_max_len = 7.5;
    let t = on_shell(&p, Point3::new(3.0, 0.0, PLANE), |b, lvl| walk(b, lvl, &[pt(60.0, 0.0)]));
    assert_eq!(steep(&t, 3.0), Vec::new());
    let (mut run, mut dir) = (0.0_f64, 0.0_f64);
    for m in &t.moves {
        let d = m.to.x - m.from.x;
        let down = slope(m) > 1e-6;
        run = if down && d.signum() == dir { run + d.abs() } else { d.abs() * f64::from(u8::from(down)) };
        dir = d.signum();
        assert!(run <= 7.5 + 1e-6, "a leg of {run} mm down to X {}", m.to.x);
    }
    assert!((8..60).all(|x| (cut_at(&t, f64::from(x)) - DEEP).abs() < 1e-9));
}

#[test]
fn a_line_too_short_for_the_angle_stays_on_the_plane_and_says_so() {
    let t = on_shell(&params(), Point3::new(4.15, 0.0, PLANE), |b, lvl| walk(b, lvl, &[pt(4.3, 0.0)]));
    assert!(t.moves.iter().all(|m| m.to.z == PLANE), "{:?}", t.moves);
    assert_eq!(t.notes, vec![SHELL_KEPT.to_string()]);
}

#[test]
fn a_landing_with_no_line_is_plunged_by_name_or_refused() {
    let run = |cc: bool| {
        let mut p = params();
        p.links.approach.center_cutting = cc;
        on_shell(&p, Point3::new(20.0, 0.0, DEEP), |b, lvl| {
            fence(b, 20.4);
            walk(b, lvl, &[pt(22.0, 0.0)]);
            assert_eq!(b.at(), Point3::new(22.0, 0.0, DEEP));
        })
    };
    let t = run(true);
    assert_eq!(t.notes, vec![SHELL_PLUNGED.to_string()]);
    assert_eq!(crate::approach::refusal(&t), None);
    let why = crate::approach::refusal(&run(false)).expect("no plunge into solid for this tool");
    assert!(why.contains("a crossing hop"), "{why}");
}

#[test]
fn the_zig_cuts_every_floor_and_never_dives() {
    let g = 0.05;
    let floors: [&[f64]; 5] = [&[0.0, -2.0, -2.0], &[0.0, -2.0, 0.5, -2.0, -1.0, -3.0], &[-3.0, 0.9], &[-1.0; 9], &[1.0, 1.0, -1.0, 1.0]];
    for f in floors {
        let tips: Vec<Vertex> = f.iter().enumerate().map(|(i, &z)| (pt(3.0 * i as f64, 0.0), z)).collect();
        let line = shallow_pits(&tips, g);
        let legs = zig(&line, 1.0, g).expect("a zig");
        let mut cut = vec![f64::INFINITY; line.len()];
        cut[0] = 1.0;
        let (mut at, mut z) = (0_usize, 1.0);
        for (i, to) in legs {
            assert_eq!(at.abs_diff(i), 1, "vertex by vertex");
            assert!(to >= line[i].1 - 1e-12, "under the floor");
            assert!(z - to <= g * 3.0 + 1e-12 || to >= cut[i] - 1e-12, "{f:?}: {z} to {to} into stock");
            cut[i] = to.min(cut[i]);
            (at, z) = (i, to);
        }
        assert!(cut.iter().zip(&line).all(|(c, v)| (c - v.1).abs() <= 1e-9), "{f:?}: {cut:?}");
    }
    let short: Vec<Vertex> = vec![(pt(0.0, 0.0), -9.0), (pt(0.1, 0.0), -9.0)];
    assert!(zig(&short, 1.0, g).is_none(), "2000 turns are no ramp");
}

#[test]
fn a_pit_of_one_vertex_is_cut_only_as_deep_as_the_angle_goes() {
    let line = |f: &[f64]| -> Vec<Vertex> { f.iter().enumerate().map(|(i, &z)| (pt(2.0 * i as f64, 0.0), z)).collect() };
    let of = |f: &[f64]| -> Vec<f64> { shallow_pits(&line(f), 0.05).iter().map(|v| v.1).collect() };
    assert_eq!(of(&[0.0, -2.0, -1.0]), vec![0.0, -1.1, -1.0], "from the lower side");
    assert_eq!(of(&[-3.0, 0.0]), vec![-0.1, 0.0], "a start has one side");
    assert_eq!(of(&[0.0, -2.0, -2.5, 0.0]), vec![0.0, -2.0, -2.1, 0.0], "two low ones are a line, and the deeper one a pit in it");
    assert_eq!(of(&[0.0, -2.0, -2.0, 0.0]), vec![0.0, -2.0, -2.0, 0.0]);
}

#[test]
fn a_start_that_stays_higher_than_its_tip_is_said_too() {
    // The link came in 1 mm over the tip of the start, and the pass goes up
    // from there: no line leads down to that tip.
    let t = on_shell(&params(), Point3::new(4.5, 0.0, DEEP + 1.0), |b, lvl| walk(b, lvl, &[pt(3.0, 0.0), pt(-5.0, 0.0)]));
    assert_eq!(t.notes, vec![SHELL_KEPT.to_string()], "{:?}", t.moves);
    assert_eq!(steep(&t, 3.0), Vec::new());
}
