//! Unit tests for tangent-join true-up on wear-compensated spans (#9911).
//! Provenance: synthetic plane tangency fixtures (line and circle).

use super::*;
use crate::cl::MoveKind;
use crate::geometry::Point3;

fn line(a: (f64, f64), b: (f64, f64)) -> Move {
    Move::new(MoveKind::Feed, Point3::new(a.0, a.1, -1.0), Point3::new(b.0, b.1, -1.0), Some(100.0))
}

fn arc(a: (f64, f64), b: (f64, f64), c: (f64, f64)) -> Move {
    line(a, b).with_arc(Point2::new(c.0, c.1), true)
}

/// The largest turn (rad) at a join that is no real corner.
fn worst(v: &[Move]) -> f64 {
    let b: Vec<Block> = v
        .iter()
        .map(|m| Block {
            from: Point2::new(m.from.x, m.from.y),
            to: Point2::new(m.to.x, m.to.y),
            arc: m.arc.map(|a| (a.center, (m.from.x - a.center.x).hypot(m.from.y - a.center.y), a.ccw)),
            run: 0,
        })
        .collect();
    b.windows(2)
        .map(|w| {
            let (t, u) = (w[0].tangent(w[0].to).unwrap(), w[1].tangent(w[1].from).unwrap());
            cross(t, u).atan2(dot(t, u)).abs()
        })
        .filter(|a| *a < NEAR)
        .fold(0.0, f64::max)
}

#[test]
fn a_fitted_corner_arc_lands_on_its_two_walls() {
    let v = [
        line((4.0, 3.0), (4.0, 2.0)),
        arc((4.0, 2.0), (6.0, 0.0), (6.0, 2.0)),
        line((6.0, 0.0), (17.98, 0.0)),
        arc((17.98, 0.0), (20.0, 2.02), (18.0, 2.0)),
        line((20.0, 2.02), (20.0, 9.0)),
        arc((20.0, 9.0), (18.0, 11.0), (18.0, 9.0)),
        line((18.0, 11.0), (17.0, 11.0)),
    ];
    assert!(worst(&v) > 5e-3);
    let t = true_up(&v, 0.01, (true, true));
    assert!(worst(&t) < 1e-9, "{}", worst(&t));
    assert!((t[2].to.x - 18.0).abs() < 1e-3 && (t[4].from.y - 2.0).abs() < 1e-3, "{t:?}");
    assert_eq!((t[0].from, t[6].to), (v[0].from, v[6].to));
    assert!(t.windows(2).all(|w| w[0].to == w[1].from));
}

#[test]
fn the_halves_of_one_bore_share_its_centre() {
    let r = 3.0;
    let at = |a: f64, r: f64| (r * a.cos(), r * a.sin());
    let (s, m) = (at(0.0, r - 0.005), at(3.0, r));
    let lead = (r - 0.005 - 1.0, 0.0);
    let v = [
        line((lead.0 - 0.5, -1.0), (lead.0, -1.0)),
        arc((lead.0, -1.0), s, lead),
        arc(s, m, (0.004, 0.003)),
        arc(m, s, (-0.002, 0.004)),
        arc(s, (lead.0, 1.0), lead),
        line((lead.0, 1.0), (lead.0 - 0.5, 1.0)),
    ];
    let t = true_up(&v, 0.01, (true, true));
    assert!(worst(&v) > 1e-3 && worst(&t) < 1e-9, "{} {}", worst(&v), worst(&t));
    assert_eq!(t[2].arc, t[3].arc, "one circle");
}

#[test]
fn a_real_corner_and_a_real_kink_stay() {
    let (c, r) = ((9.0 + 10.0 * 0.15_f64.sin(), -5.0 + 10.0 * 0.15_f64.cos()), 10.0);
    let v = [
        line((4.0, 3.0), (4.0, 2.0)),
        arc((4.0, 2.0), (6.0, 0.0), (6.0, 2.0)),
        line((6.0, 0.0), (9.0, 0.0)),
        line((9.0, 0.0), (9.0, -5.0)),
        line((9.0, -5.0), (12.0, -5.0)),
        arc((12.0, -5.0), (c.0 + 3.0 + r * 0.6, c.1 - r * 0.8), (c.0 + 3.0, c.1)),
        line((c.0 + 3.0 + r * 0.6, c.1 - r * 0.8), (30.0, 0.0)),
    ];
    let t = true_up(&v, 0.01, (true, false));
    for (a, b) in v.iter().zip(&t) {
        assert!((a.to.x - b.to.x).hypot(a.to.y - b.to.y) < 1e-6, "{a:?} {b:?}");
    }
}

#[test]
fn a_tangent_join_leaves_no_sliver_behind() {
    // Synthetic pocket wall with an R=0.8 corner arc and three fitted chords
    // before the next straight wall and a two-piece corner arc.
    let r = 0.8_f64;
    let a0 = 12.0_f64.to_radians();
    let c1 = (12.0, 2.0);
    let on = |c: (f64, f64), deg: f64| (c.0 + r * deg.to_radians().cos(), c.1 + r * deg.to_radians().sin());
    let p0 = on(c1, -78.0);
    let w0 = (p0.0 - 15.0 * a0.cos(), p0.1 - 15.0 * a0.sin());
    let pre = (w0.0 - 2.0 * a0.cos(), w0.1 - 2.0 * a0.sin());
    let (p1, p2, p3, p4) = (on(c1, -1.8), on(c1, -1.2), on(c1, -0.6), on(c1, 0.0));
    let c2 = (12.0, 3.2);
    let (p5, p6, p7) = (on(c2, 0.0), on(c2, 55.0), on(c2, 90.0));
    let v = [
        line(pre, w0),
        line(w0, p0),
        arc(p0, p1, c1),
        line(p1, p2),
        line(p2, p3),
        line(p3, p4),
        line(p4, p5),
        arc(p5, p6, c2),
        arc(p6, p7, (c2.0 + 0.003, c2.1 - 0.004)),
        line(p7, (10.0, 4.0)),
    ];
    let slivers = crate::machining2d::contour_comp_clean::tests::slivers;
    let t = true_up(&v, 0.01, (false, false));
    assert_eq!(slivers(&t), 0, "{t:?}");
    assert!(slivers(&on_tangents(&v, 0.0151, (false, false))) > 0, "tangent pass alone leaves the chords");
    assert_eq!((t[0].from, t[t.len() - 1].to), (v[0].from, v[v.len() - 1].to));
    assert!(worst(&t) < 1e-9, "{}", worst(&t));
}

#[test]
fn true_up_wear_falls_back_when_snapping_would_shorten_an_engage_lead() {
    // Engage straight is exactly 0.25 mm; wall tilt shifts the lead circle slightly
    // so snapping shortens the engage block to ~0.222 mm (< 0.25 mm).
    let v = [
        line((4.0, 2.25), (4.0, 2.0)),
        arc((4.0, 2.0), (6.0, 0.0), (6.0, 2.0)),
        line((6.0, 0.0), (18.0, 0.02)),
        arc((18.0, 0.02), (20.0, 2.02), (18.0, 2.02)),
        line((20.0, 2.02), (20.0, 9.0)),
        arc((20.0, 9.0), (18.0, 11.0), (18.0, 9.0)),
        line((18.0, 11.0), (17.0, 11.0)),
    ];
    let snapped = true_up(&v, 0.01, (true, true));
    let len0 = |m: &Move| (m.to.x - m.from.x).hypot(m.to.y - m.from.y);
    assert!(len0(&snapped[0]) < 0.25, "raw true_up shortened engage to {}", len0(&snapped[0]));
    let guarded = crate::machining2d::contour_comp_wear::true_up_wear(&v, 0.01, (true, true), (0.25, 0.25));
    assert_eq!(guarded, v, "true_up_wear preserves the 0.25 mm straight engage");
}
