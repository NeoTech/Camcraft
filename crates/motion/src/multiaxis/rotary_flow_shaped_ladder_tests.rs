//! #8246: the floor prism a flat or bull-nose stepdown level is seated
//! against holds the floor cylinder wholly inside it, stands no more than
//! `SAG` outside it, and lifts a cutter under the floor back onto it.
//!
//! Provenance: our own fixtures (a floor about a tilted axis).

use super::*;
use crate::multiaxis::rotary_shaped_drop::ShapedDrop;

fn tilted() -> Axis {
    let d = Point3::new(1.0, 2.0, 2.0);
    Axis { origin: Point3::new(3.0, -1.0, 2.0), dir: Point3::new(d.x / 3.0, d.y / 3.0, d.z / 3.0) }
}

/// The distance of `q` from the axis line, and its station along it.
fn cyl(ax: &Axis, q: Point3) -> (f64, f64) {
    let w = q - ax.origin;
    let v = w.dot(ax.dir);
    let r = Point3::new(w.x - ax.dir.x * v, w.y - ax.dir.y * v, w.z - ax.dir.z * v);
    (r.dot(r).sqrt(), v)
}

/// Every face of the prism touches the floor from outside: its nearest
/// point to the axis (the middle of its width) stands on the floor, its
/// corners at most `SAG` out, over the whole span asked for.
#[test]
fn the_floor_prism_holds_its_cylinder_inside_and_stands_at_most_sag_outside() {
    let ax = tilted();
    for f in [0.4, 6.0, 41.0] {
        let t = floor_prism(&ax, f, (-2.0, 7.5)).expect("a floor");
        assert!(t.len() >= 2 * MIN_SIDES as usize, "{f}: {} faces", t.len());
        for tri in &t {
            for q in [tri.a, tri.b, tri.c] {
                let (r, v) = cyl(&ax, q);
                assert!(r >= f && r - f <= SAG, "{f}: a corner stands at {r}");
                assert!((v + 2.0).abs() < 1e-9 || (v - 7.5).abs() < 1e-9, "{f}: a corner at station {v}");
            }
            // The face's two corners at one station: their middle is the
            // face's nearest point to the axis there.
            let (p, q) = if (cyl(&ax, tri.a).1 - cyl(&ax, tri.b).1).abs() < 1e-9 { (tri.a, tri.b) } else { (tri.b, tri.c) };
            let (r, _) = cyl(&ax, Point3::new(0.5 * (p.x + q.x), 0.5 * (p.y + q.y), 0.5 * (p.z + q.z)));
            assert!(r >= f - 1e-9 && r <= f + 1e-9, "{f}: a face's middle stands at {r}");
        }
    }
}

/// A floor that is no radius, an empty span, or a floor past the most
/// sides the prism takes is refused by name.
#[test]
fn a_floor_that_cannot_be_laid_is_refused_by_name() {
    let ax = tilted();
    for (f, span) in [(0.0, (0.0, 1.0)), (f64::NAN, (0.0, 1.0)), (3.0, (1.0, 1.0)), (3.0, (0.0, f64::INFINITY)), (1e5, (0.0, 1.0))] {
        let e = floor_prism(&ax, f, span).expect_err("refused").to_string();
        assert!(e.contains("Rotary Flow: a stepdown floor"), "{f} {span:?}: {e}");
    }
}

/// A flat end mill and a bull nose whose tips stand under the floor on
/// its radial are lifted onto it: never left under it, never lifted more
/// than `SAG` over it.
#[test]
fn the_seat_lifts_a_cutter_under_the_floor_back_onto_it() {
    let ax = Axis { origin: Point3::new(0.0, 0.0, 0.0), dir: Point3::new(1.0, 0.0, 0.0) };
    let f = 12.0;
    let prism = floor_prism(&ax, f, (-5.0, 15.0)).expect("a floor");
    for corner in [0.0, 0.5] {
        let cut = ShapedCutter { radius: 1.5, corner, shank_radius: 1.5, flute_len: 20.0 };
        let drop = ShapedDrop::new(&prism, &ax, &cut).expect("drop");
        for k in 0..37 {
            let a = 0.17 * k as f64;
            let n = Point3::new(0.0, a.cos(), a.sin());
            let tip = Point3::new(4.0, (f - 0.3) * n.y, (f - 0.3) * n.z);
            let t = drop.lift(tip, n).expect("read").expect("the floor is under the cutter");
            let seated = f - 0.3 + t;
            assert!(seated >= f - 1e-9 && seated <= f + SAG, "corner {corner}, at {a:.2}: the tip seats at {seated}");
        }
    }
}

/// The joins between levels are proved as every rapid is: a rapid that
/// would carry the cutter through the part is refused by name, one that
/// stands clear of it passes.
#[test]
fn a_join_rapid_through_the_part_is_refused_by_name() {
    use crate::cl::{Move, MoveKind};
    let ax = Axis { origin: Point3::new(0.0, 0.0, 0.0), dir: Point3::new(1.0, 0.0, 0.0) };
    let part = floor_prism(&ax, 5.0, (0.0, 10.0)).expect("a bar");
    let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("a catalog flat end mill");
    let cut = ShapedCutter::of(KIND, &tool).expect("a flat end mill");
    let p = RotaryFlowParams {
        tool: &tool,
        stepover: Some(1.0),
        tolerance: 0.01,
        clearance: 20.0,
        retract: None,
        feed: 400.0,
        plunge_feed: 100.0,
        climb: true,
        link_style: crate::multiaxis::RotaryLinkStyle::Lift,
        lateral_shift: 0.0,
        pass_lead: crate::multiaxis::RotaryLead::None,
        lean_about_axis: false,
    };
    let up = [0.0, 0.0, 1.0];
    let rapid = |a: Point3, b: Point3| {
        let mut m = Move::new(MoveKind::Rapid, a, b, None);
        m.axis = Some(up);
        m
    };
    let (over_a, over_b) = (Point3::new(-2.0, 0.0, 9.0), Point3::new(12.0, 0.0, 9.0));
    with_seat(&part, &ax, &p, &cut, None, |s| s.clear_rapids(&[rapid(over_a, over_b)])).expect("a rapid over the bar is clear");
    let through = [rapid(over_a, Point3::new(5.0, 0.0, 4.0)), rapid(Point3::new(5.0, 0.0, 4.0), over_b)];
    let e = with_seat(&part, &ax, &p, &cut, None, |s| s.clear_rapids(&through)).expect_err("refused").to_string();
    assert!(e.contains("Rotary Flow with a flat end mill: the rapid of move 0 would carry the cutter into the part"), "{e}");
    // Both ends clear of the bar, the middle through it: proved along its
    // whole length, not at its end points.
    let (side_a, side_b) = (Point3::new(5.0, -12.0, 4.0), Point3::new(5.0, 12.0, 4.0));
    let across = [rapid(over_a, side_a), rapid(side_a, side_b)];
    let e = with_seat(&part, &ax, &p, &cut, None, |s| s.clear_rapids(&across)).expect_err("refused").to_string();
    assert!(e.contains("Rotary Flow with a flat end mill: the rapid of move 1 would carry the cutter into the part"), "{e}");
    // The joined ladder's own finish proves its rapids: a join through
    // the part is refused there, one over it is sent.
    let joined = Toolpath::new;
    let e = finish(joined(across.to_vec()), &part, &ax, &p, &cut).expect_err("refused").to_string();
    assert!(e.contains("the rapid of move 1 would carry the cutter into the part"), "{e}");
    finish(joined(vec![rapid(over_a, over_b)]), &part, &ax, &p, &cut).expect("a join over the bar is sent");
}
