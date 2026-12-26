//! #8072: pins of the reading after its first review. A slot that the pass
//! stays out of, walls with draft, the grown ball's search against a plain
//! search of our own, the lattice, the top, rapids, winding, ties, and the
//! cancel. Self-made parts. Provenance: our own tests.

use super::tests::{along_y, fp, run, slot, stock_on, R};
use super::*;
use crate::cl::{Move, MoveKind};

/// A cut along Y at each `x`, with the ball centre at `z`.
pub(super) fn lines(xs: &[f64], z: f64) -> Toolpath {
    let at = |x: f64, y: f64| Point3::new(x, y, z - R);
    Toolpath::new(xs.iter().map(|&x| Move::new(MoveKind::Feed, at(x, -12.0), at(x, 12.0), Some(1000.0))).collect())
}

pub(super) fn leave(s: f64) -> Leave {
    Leave::of(s).expect("an allowance")
}

/// A slot along Y with walls that lean `draft` degrees: `floor` wide at z 4,
/// 20 deep, moved by `dx` and turned `turn` degrees about Z.
fn drafted(floor: f64, draft: f64, dx: f64, turn: f64) -> Vec<Triangle> {
    let (h, w) = (floor * 0.5, floor * 0.5 + 20.0 * draft.to_radians().tan());
    let (s, c) = turn.to_radians().sin_cos();
    let place = |p: Point3| Point3::new((p.x + dx) * c - p.y * s, (p.x + dx) * s + p.y * c, p.z);
    along_y(&[(-14.0, 24.0), (-w, 24.0), (-h, 4.0), (h, 4.0), (w, 24.0), (14.0, 24.0)]).iter().map(|t| Triangle::new(place(t.a), place(t.b), place(t.c))).collect()
}

/// The pass stays over the plate, 8 mm to each side of the slot: no ball of
/// it stands over the slot's floor. The floor keeps the most and is named.
#[test]
fn a_slot_that_the_pass_stays_out_of_is_named_on_its_floor() {
    let part = slot(6.4);
    let path = lines(&[-8.0, 8.0], 10.0 + R + 0.3);
    let found = tight_spot(&part, &path, &fp(), leave(0.3), None).expect("read").expect("the slot is named");
    assert!((found.at.z - 4.0).abs() < 1e-9 && found.at.x.abs() < 3.2, "on the floor: {found:?}");
    assert!((found.kept - stock_on(&path, found.at)).abs() < 1e-9 && found.kept > 6.0, "{found:?}");
    // A slot that takes the grown ball too is the pass's own miss.
    assert_eq!(tight_spot(&slot(8.0), &path, &fp(), leave(0.3), None).expect("read"), None);
}

/// Between walls that lean a little the ball wedges over the floor, or just
/// reaches it. The place is found wherever the lattice falls, with the same
/// amount, and it is the lowest ground that the tool touches.
#[test]
fn a_slot_with_draft_is_named_at_its_lowest_ground_wherever_the_lattice_falls() {
    let tall = Finish3DParams { top_z: 24.0, clearance_z: 40.0, ..fp() };
    // At 10 degrees the ball with its allowance comes down to the floor too.
    assert_eq!(run(&drafted(5.589, 10.0, 0.0, 0.0), &tall, 0.3, None).1, None);
    for (draft, s) in [(1.0, 0.3), (3.0, 0.3), (3.0, 0.1), (5.0, 0.3)] {
        // The 6 mm ball between the walls: its centre height and where it touches.
        let a = f64::to_radians(draft);
        let centre = 4.0 + (R / a.cos() - 5.589 * 0.5) / a.tan();
        // With more draft the ball comes down to the floor before it wedges.
        let low = if centre > 4.0 + R { centre - R * a.sin() } else { 4.0 };
        let mut amounts = Vec::new();
        for k in 0..5 {
            let (_, found) = run(&drafted(5.589, draft, 0.15 * f64::from(k), 0.0), &tall, s, None);
            let found = found.unwrap_or_else(|| panic!("draft {draft}, {s} mm, moved {k}: no place"));
            assert!((found.at.z - low).abs() < 0.02, "draft {draft}, {s} mm, moved {k}: {found:?}, the lowest ground that the tool touches is at z {low}");
            amounts.push(found.kept);
        }
        let (least, most) = (amounts.iter().copied().fold(f64::INFINITY, f64::min), amounts.iter().copied().fold(0.0, f64::max));
        assert!(most - least < 0.03 * most, "draft {draft}, {s} mm: {amounts:?}");
        // Turned 30 degrees about Z: the same place and amount.
        let (_, turned) = run(&drafted(5.589, draft, 0.0, 30.0), &tall, s, None);
        let turned = turned.unwrap_or_else(|| panic!("draft {draft}, {s} mm, turned: no place"));
        assert!((turned.at.z - low).abs() < 0.02 && (turned.kept - most).abs() < 0.1 * most, "draft {draft}, {s} mm: turned {turned:?}, straight {amounts:?}");
    }
}

/// One push out of two walls at once is the exact wedge point.
#[test]
fn a_push_out_of_two_leaning_walls_is_one_step() {
    let a = f64::to_radians(2.0);
    let (left, right) = ((Point3::new(a.cos(), 0.0, a.sin()), 1.0), (Point3::new(-a.cos(), 0.0, a.sin()), 1.0));
    let c = out_of(Point3::new(0.3, 0.0, 0.0), right, [Some(left), None]);
    assert!((dot(left.0, c) - 1.0).abs() < 1e-9 && (dot(right.0, c) - 1.0).abs() < 1e-9, "{c:?}");
    assert!(c.x.abs() < 1e-9 && (c.z - 1.0 / a.sin()).abs() < 1e-6, "{c:?}");
    // A wall that the ball is clear of does not pull it back.
    let free = out_of(Point3::new(5.0, 0.0, 0.0), (Point3::new(0.0, 0.0, 1.0), 2.0), [Some(left), None]);
    assert!((free.x - 5.0).abs() < 1e-12 && (free.z - 2.0).abs() < 1e-12, "{free:?}");
}

/// The lowest centre height of a ball of radius `rho` over `(x, y)`: our
/// own drop on the faces, edges and corners of `tris`.
fn drop_z(tris: &[Triangle], x: f64, y: f64, rho: f64) -> f64 {
    let mut z = f64::NEG_INFINITY;
    for t in tris {
        for v in [t.a, t.b, t.c] {
            let d2 = (v.x - x).powi(2) + (v.y - y).powi(2);
            if d2 <= rho * rho {
                z = z.max(v.z + (rho * rho - d2).sqrt());
            }
        }
        for (a, b) in [(t.a, t.b), (t.b, t.c), (t.c, t.a)] {
            let (dx, dy, dz) = (b.x - a.x, b.y - a.y, b.z - a.z);
            let h = dx.hypot(dy);
            if h < 1e-9 {
                continue;
            }
            let (along, off) = (((x - a.x) * dx + (y - a.y) * dy) / h, ((x - a.x) * dy - (y - a.y) * dx) / h);
            if off.abs() > rho {
                continue;
            }
            // A circle of radius `w` over the edge, in the edge's upright plane.
            let (w, l) = ((rho * rho - off * off).sqrt(), h.hypot(dz));
            let touch = along + w * dz / l;
            if (0.0..=h).contains(&touch) {
                z = z.max(a.z + dz * along / h + w * l / h);
            }
        }
        let n = t.normal();
        let n = if n.z < 0.0 { Point3::new(-n.x, -n.y, -n.z) } else { n };
        if n.z > 1e-9 {
            let (cx, cy) = (x - rho * n.x, y - rho * n.y);
            let side = |p: Point3, q: Point3| (q.x - p.x) * (cy - p.y) - (q.y - p.y) * (cx - p.x);
            let (e, f, g) = (side(t.a, t.b), side(t.b, t.c), side(t.c, t.a));
            if (e >= 0.0 && f >= 0.0 && g >= 0.0) || (e <= 0.0 && f <= 0.0 && g <= 0.0) {
                z = z.max(t.a.z - (n.x * (cx - t.a.x) + n.y * (cy - t.a.y)) / n.z + rho * n.z);
            }
        }
    }
    z
}

/// How near a ball of radius `rho` that comes from above gets to `p`: a
/// plain search over where its centre stands, finer about the best five times.
fn plain_gap(tris: &[Triangle], p: Point3, rho: f64) -> f64 {
    let reach = 2.0 * rho + 0.6;
    let near: Vec<Triangle> = tris.iter().filter(|t| [t.a, t.b, t.c].iter().any(|v| (v.x - p.x).abs() <= reach && (v.y - p.y).abs() <= reach)).copied().collect();
    let gap = |x: f64, y: f64| {
        let dz = (drop_z(&near, x, y, rho) - p.z).max(0.0);
        ((x - p.x).hypot(y - p.y).hypot(dz) - rho).max(0.0)
    };
    let (mut c, mut half, mut best) = ((p.x, p.y), rho + 0.5, f64::INFINITY);
    for _ in 0..5 {
        let (o, step) = (c, half / 40.0);
        for i in -40..=40 {
            for j in -40..=40 {
                let (x, y) = (o.0 + step * f64::from(i), o.1 + step * f64::from(j));
                let v = gap(x, y);
                if v < best {
                    (best, c) = (v, (x, y));
                }
            }
        }
        half *= 0.15;
    }
    best
}

/// A rippled relief (the part of the first review's finding): the grown
/// ball's search must not say "does not fit" where a plain search of the
/// same ball comes within 0.03 mm.
#[test]
fn the_grown_ball_is_searched_from_several_sides() {
    let z = |x: f64, y: f64| 9.0 + 2.2 * (x * 0.55 + 0.3 * y).sin() * (y * 0.4).cos() + 0.8 * (x * 1.1 - y * 0.7).sin();
    let p = |i: i32, j: i32| Point3::new(f64::from(i), f64::from(j), z(f64::from(i), f64::from(j)));
    let part: Vec<Triangle> = (-18..18)
        .flat_map(|i| (-14..14).map(move |j| (i, j)))
        .flat_map(|(i, j)| [Triangle::new(p(i, j), p(i + 1, j), p(i + 1, j + 1)), Triangle::new(p(i, j), p(i + 1, j + 1), p(i, j + 1))])
        .collect();
    let (s, fits) = (0.3, 0.05 + 0.3 * 0.3 / 3.3);
    let ground = Ground { sups: build_sups(&part, R + s), top: 20.0, bottom: R, area: None };
    let pass = Pass::of(&lines(&[-18.0, 18.0], 30.0), R, R + 1.0).expect("a pass");
    let (mut asked, mut said) = (0, 0);
    for (q, n) in columns(&part, &pass, R) {
        let Some(c) = ground.stand(q, n, R) else { continue };
        for at in ground.touched(c, R, |_| true) {
            asked += 1;
            if ground.gap(at, c, R + s, fits) > fits {
                said += 1;
                let plain = plain_gap(&part, at, R + s);
                assert!(plain > 0.03, "at {at:?} the search says no fit, and a plain search comes within {plain}");
            }
        }
    }
    assert!(asked > 1500 && said < asked, "{said} of {asked}");
}

/// A slot that gets wider along Y, as a height field of long facets: its
/// walls are a little twisted. The grown ball comes nearest to a place on
/// the floor from the wide side, not from above it: the search must find
/// that way too.
#[test]
fn in_a_slot_that_gets_wider_the_grown_ball_comes_from_the_wide_side() {
    let wall = |a: f64| a * a * (3.0 - 2.0 * a);
    let z = |x: f64, y: f64| 8.0 + 6.0 * wall(((x.abs() - 2.7 - 0.06 * (y + 14.0)) / 0.25).clamp(0.0, 1.0));
    let p = |i: i32, j: i32| Point3::new(f64::from(i) * 0.25, f64::from(j) * 7.0, z(f64::from(i) * 0.25, f64::from(j) * 7.0));
    let part: Vec<Triangle> = (-72..72)
        .flat_map(|i| (-2..2).map(move |j| (i, j)))
        .flat_map(|(i, j)| [Triangle::new(p(i, j), p(i + 1, j), p(i + 1, j + 1)), Triangle::new(p(i, j), p(i + 1, j + 1), p(i, j + 1))])
        .collect();
    let (s, fits) = (0.3, 0.05 + 0.3 * 0.3 / 3.3);
    let ground = Ground { sups: build_sups(&part, R + s), top: 20.0, bottom: R, area: None };
    let pass = Pass::of(&lines(&[-8.0, 8.0], 14.0 + R + s), R, R + 1.0).expect("a pass");
    let (mut asked, mut said) = (0, 0);
    for (q, n) in columns(&part, &pass, R) {
        let Some(c) = ground.stand(q, n, R) else { continue };
        for at in ground.touched(c, R, |_| true).into_iter().filter(|at| at.z < 8.0 + 1e-6) {
            asked += 1;
            if ground.gap(at, c, R + s, fits) > fits {
                said += 1;
                let plain = plain_gap(&part, at, R + s);
                assert!(plain > fits - 0.01, "at {at:?} the search says no fit, and a plain search comes within {plain}");
            }
        }
    }
    assert!(asked > 20 && said > 0 && said < asked, "{said} of {asked}");
}
