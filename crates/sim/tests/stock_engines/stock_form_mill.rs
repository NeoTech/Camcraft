//! #3371: the column engine cuts a form mill by its outline - a
//! roundover, a cove, an ogee and a drawn bit (ball, concave arc, flare,
//! wall). Each cut is held against the bit's own circles, written here
//! independently of `form_outline`, and a dense scan of the move.
//!
//! The bounds are held as the solid law states them: a point of a bound
//! stands at most the sag from the bit's surface, along its normal. So a
//! column of the outer bound is no lower than the bit grown by the sag
//! cuts it, and one of the inner bound no higher than the bit shrunk by
//! the sag. On a steep wall the two heights differ by more than the sag.
//! Provenance: elementary circle geometry and the swept-volume law; our
//! own self-made bits and programs.
//!
//! Gate map (M4.4): covers camcraft_sim::stock_sim::{form_outline,
//! dexel_form} and the form arm of dexel_arc.

use super::stock_taper_tip::{arc, feed, p};
use camcraft_sim::cl::{Move, MoveKind};
use camcraft_sim::geo2d::Point2;
use camcraft_sim::geometry::{cube, Point3};
use camcraft_sim::stock_sim::{
    deviate, simulate_form, CarriedStock, Dexel, FormOutline, DEV_TOL, FORM_PILOT_REFUSAL, FORM_SAG,
};
use camcraft_tools::form_mill::{FormPreset, FormSpec};
use camcraft_tools::meridian::{Bound, Meridian};
use std::sync::Arc;

type Lift = fn(f64) -> f64;

/// One bit: its outline, its lowest steel by the circles of its form,
/// and its radius.
struct Bit {
    name: &'static str,
    spec: FormSpec,
    lift: Lift,
    r: f64,
}

fn side(rad: f64, e: f64) -> f64 {
    (rad * rad - e * e).max(0.0).sqrt()
}

/// Flat to 2, then the quarter circle of 3 about (z 0, r 5).
fn roundover(d: f64) -> f64 {
    if d <= 2.0 { 0.0 } else { side(3.0, 5.0 - d) }
}

/// Flat to 2, then the quarter circle of 3 about (z 3, r 2).
fn cove(d: f64) -> f64 {
    if d <= 2.0 { 0.0 } else { 3.0 - side(3.0, d - 2.0) }
}

/// Flat to 1, a concave quarter of 2 about (0, 3), a 0.5 step at z 2,
/// a convex quarter of 1.5 about (3.5, 3.5).
fn ogee(d: f64) -> f64 {
    if d <= 1.0 {
        0.0
    } else if d < 3.0 {
        side(2.0, 3.0 - d)
    } else if d <= 3.5 {
        2.0
    } else {
        3.5 - side(1.5, d - 3.5)
    }
}

/// A ball of 2, a concave arc of 3 about (2, 5) up to 45 degrees, a
/// 45-degree flare out to 6, a wall.
const C45: f64 = std::f64::consts::FRAC_1_SQRT_2;
fn drawn(d: f64) -> f64 {
    let (r1, z1) = (5.0 - 3.0 * C45, 2.0 + 3.0 * C45);
    if d <= 2.0 {
        2.0 - side(2.0, d)
    } else if d <= r1 {
        2.0 + side(3.0, 5.0 - d)
    } else {
        z1 + (d - r1)
    }
}

fn bits() -> Vec<Bit> {
    let preset = |q| FormSpec::from_preset(q, 0.0).expect("a preset");
    let (r1, z1) = (5.0 - 3.0 * C45, 2.0 + 3.0 * C45);
    let points = vec![[0.0, 0.0, 2.0], [2.0, 2.0, -3.0], [z1, r1, 0.0], [z1 + 6.0 - r1, 6.0, 0.0], [12.0, 6.0, 0.0]];
    vec![
        Bit { name: "roundover", spec: preset(FormPreset::Roundover { radius: 3.0, pilot_radius: 2.0, height: 8.0 }), lift: roundover, r: 5.0 },
        Bit { name: "cove", spec: preset(FormPreset::Cove { radius: 3.0, pilot_radius: 2.0, height: 8.0 }), lift: cove, r: 5.0 },
        Bit { name: "ogee", spec: preset(FormPreset::Ogee { radius: 2.0, radius2: 1.5, step: 0.5, pilot_radius: 1.0, height: 8.0 }), lift: ogee, r: 5.0 },
        Bit { name: "drawn", spec: FormSpec { preset: None, pilot_len: 0.0, points }, lift: drawn, r: 6.0 },
    ]
}

fn outline(spec: &FormSpec) -> Arc<FormOutline> {
    let m = Meridian::new(spec.spun(), spec.cutting()).expect("a meridian");
    Arc::new(FormOutline::of(&m).expect("an outline"))
}

fn cut(b: &Bit, moves: &[Move], bound: Bound) -> Dexel {
    let mut dex = Dexel::block(-9.0, -9.0, 9.0, 9.0, 12.0, 0.31).expect("block");
    simulate_form(&mut dex, moves, &outline(&b.spec), bound).unwrap_or_else(|e| panic!("{}: {e}", b.name));
    dex
}

fn columns(dex: &Dexel) -> impl Iterator<Item = (Point2, f64)> + '_ {
    (0..dex.nx * dex.ny).map(|k| (dex.center(k % dex.nx, k / dex.nx), dex.top_at(k)))
}

#[test]
fn the_outline_is_the_bits_own_circles() {
    for b in bits() {
        let o = outline(&b.spec);
        assert!((o.radius() - b.r).abs() < 1e-12, "{}", b.name);
        for i in 0..=1000 {
            let d = b.r * f64::from(i) / 1000.0;
            // On a step the lower face holds; both sides of it are read.
            let got = o.lift(d).expect("inside the bit");
            assert!((got - (b.lift)(d)).abs() < 1e-7, "{} at {d}: {got} vs {}", b.name, (b.lift)(d));
        }
        assert_eq!(o.lift(b.r + 1e-6), None, "{}: past the radius", b.name);
    }
}

#[test]
fn a_plunge_a_groove_and_a_level_arc_are_exact_in_both_bounds() {
    let groove = |q: Point2| q.y.hypot((q.x.abs() - 3.0).max(0.0));
    let ring = |q: Point2| (q.x.hypot(q.y) - 3.0).abs();
    let c = Point2::new(0.0, 0.0);
    type Case<'a> = (&'a str, Vec<Move>, &'a dyn Fn(Point2) -> f64);
    let cases: [Case; 3] = [
        ("plunge", vec![feed(p(0.0, 0.0, 20.0), p(0.0, 0.0, 6.0))], &|q| q.x.hypot(q.y)),
        ("groove", vec![feed(p(-3.0, 0.0, 6.0), p(3.0, 0.0, 6.0))], &groove),
        ("ring", vec![arc(p(3.0, 0.0, 6.0), p(-3.0, 0.0, 6.0), c, true), arc(p(-3.0, 0.0, 6.0), p(3.0, 0.0, 6.0), c, true)], &ring),
    ];
    for b in bits() {
        for (name, moves, dist) in &cases {
            for bound in [Bound::Outer, Bound::Inner] {
                let dex = cut(&b, moves, bound);
                let mut n = 0;
                for (q, top) in columns(&dex) {
                    let d = dist(q);
                    let want = if d <= b.r { (6.0 + (b.lift)(d)).min(12.0) } else { 12.0 };
                    assert!((top - want).abs() < 1e-7, "{} {name} {bound:?} {q:?}: {top} vs {want}", b.name);
                    n += usize::from(want < 12.0);
                }
                assert!(n > 200, "{} {name}: {n} columns cut", b.name);
            }
        }
    }
}

/// Where the tip is at `t` of `m`: a chord, or an XY arc about (0, 0).
fn tip(m: &Move, t: f64) -> Point3 {
    let z = m.from.z + (m.to.z - m.from.z) * t;
    let Some(a) = m.arc else {
        return p(m.from.x + (m.to.x - m.from.x) * t, m.from.y + (m.to.y - m.from.y) * t, z);
    };
    assert!(a.ccw && a.center.x == 0.0 && a.center.y == 0.0);
    let a0 = m.from.y.atan2(m.from.x);
    let sweep = (m.to.y.atan2(m.to.x) - a0).rem_euclid(std::f64::consts::TAU);
    let (rad, a) = (m.from.x.hypot(m.from.y), a0 + sweep * t);
    p(rad * a.cos(), rad * a.sin(), z)
}

/// The lowest that `m` puts the bit of `lift` and radius `r` over `q`:
/// a dense scan, then a fine one about its best place.
fn scan(m: &Move, q: Point2, r: f64, lift: impl Fn(f64) -> f64) -> f64 {
    let at = |t: f64| {
        let c = tip(m, t);
        let d = (q.x - c.x).hypot(q.y - c.y);
        if d <= r { c.z + lift(d) } else { f64::INFINITY }
    };
    let least = |lo: f64, hi: f64, n: u32| {
        (0..=n).map(|i| lo + (hi - lo) * f64::from(i) / f64::from(n)).map(|t| (at(t), t)).fold((f64::INFINITY, lo), |a, b| if b.0 < a.0 { b } else { a })
    };
    let (_, t) = least(0.0, 1.0, 1500);
    least((t - 2e-3).max(0.0), (t + 2e-3).min(1.0), 1500).0
}

#[test]
fn a_climbing_move_stands_between_the_bit_grown_and_shrunk_by_the_sag() {
    let helix = arc(p(4.0, 0.0, 4.0), p(0.0, 4.0, 7.0), Point2::new(0.0, 0.0), true);
    let moves = [
        ("ramp", feed(p(-4.0, 0.0, 9.0), p(4.0, 0.0, 4.0))),
        ("steep ramp", feed(p(-0.7, 0.3, 10.0), p(0.9, -0.4, 3.0))),
        ("oblique climb", feed(p(-3.0, -2.0, 4.0), p(2.5, 3.0, 6.5))),
        ("helix", helix),
    ];
    // Of the scan (steps of 5e-6 of a move under 9 mm) and float.
    let eps = 2e-4;
    for b in bits() {
        for (name, m) in &moves {
            let (outer, inner) = (cut(&b, &[*m], Bound::Outer), cut(&b, &[*m], Bound::Inner));
            let mut n = 0;
            for ((q, lo), (_, hi)) in columns(&outer).zip(columns(&inner)) {
                let real = scan(m, q, b.r, b.lift).min(12.0);
                let s = FORM_SAG;
                let grown = scan(m, q, b.r + s, |d| (b.lift)((d - s).max(0.0)) - s).min(12.0);
                let shrunk = scan(m, q, b.r - s, |d| (b.lift)(d + s) + s).min(12.0);
                let say = format!("{} {name} {q:?}: {lo} .. {hi}, the bit {real}", b.name);
                assert!(lo <= real + 1e-9 && hi >= lo - 1e-9, "the outer bound holds the bit: {say}");
                assert!(hi >= real - eps, "the inner bound is in the bit: {say}");
                assert!(lo >= grown - eps, "the outer bound is within the sag ({grown}): {say}");
                assert!(hi <= shrunk + eps, "the inner bound is within the sag ({shrunk}): {say}");
                n += usize::from(real < 12.0);
            }
            assert!(n > 100, "{} {name}: {n} columns cut", b.name);
        }
    }
}

#[test]
fn the_verdict_sees_a_form_mill_in_the_part_and_a_pilot_in_it() {
    // The part is the block under z 6; the roundover's tip rides at 6: no gouge.
    let part = cube(p(-9.0, -9.0, 0.0), p(9.0, 9.0, 6.0)).facets;
    let b = &bits()[0];
    let level = |z: f64| vec![feed(p(-3.0, 0.0, z), p(3.0, 0.0, z))];
    let ok = deviate(&cut(b, &level(6.0), Bound::Outer), &part, DEV_TOL).expect("a verdict");
    assert_eq!(ok.gouge_cells, 0);
    let low = deviate(&cut(b, &level(5.5), Bound::Outer), &part, DEV_TOL).expect("a verdict");
    assert!(low.gouge_cells > 50, "{}", low.gouge_cells);
    // A pilot 2 mm long under a cutting edge that only touches the part's top.
    let spec = FormSpec::from_preset(FormPreset::Roundover { radius: 3.0, pilot_radius: 2.0, height: 10.0 }, 2.0).expect("a piloted bit");
    let piloted = Bit { name: "piloted", spec, lift: roundover, r: 5.0 };
    let sunk = deviate(&cut(&piloted, &level(4.0), Bound::Outer), &part, DEV_TOL).expect("a verdict");
    assert!(sunk.gouge_cells > 50, "a pilot in the part is a gouge: {}", sunk.gouge_cells);
    let mut dex = Dexel::block(-9.0, -9.0, 9.0, 9.0, 12.0, 0.31).expect("block");
    let why = simulate_form(&mut dex, &level(4.0), &outline(&piloted.spec), Bound::Inner).expect_err("a pilot leaves no known stock");
    assert!(why.to_string().contains(FORM_PILOT_REFUSAL), "{why}");
    assert!(columns(&dex).all(|(_, z)| z == 12.0), "a refusal cuts nothing");
}

#[test]
fn a_bad_outline_and_a_bad_move_are_refused_by_name() {
    let refused = |points: Vec<[f64; 3]>| {
        let spec = FormSpec { preset: None, pilot_len: 0.0, points };
        Meridian::new(spec.spun(), spec.cutting()).map_err(|e| e.to_string()).and_then(|m| FormOutline::of(&m)).expect_err("refused")
    };
    let why = refused(vec![[0.0, 0.0, 0.0], [0.0, 4.0, 0.0], [3.0, 2.0, 0.0], [8.0, 2.0, 0.0]]);
    assert!(why.contains("narrows upward from point 2") && why.contains("#896"), "{why}");
    let b = &bits()[1];
    let mut dex = Dexel::block(-9.0, -9.0, 9.0, 9.0, 12.0, 0.31).expect("block");
    let nan = [feed(p(0.0, 0.0, 9.0), p(f64::NAN, 0.0, 6.0))];
    let leaned = [Move { axis: Some([0.6, 0.0, 0.8]), ..feed(p(0.0, 0.0, 9.0), p(1.0, 0.0, 6.0)) }];
    for moves in [&nan, &leaned] {
        assert!(simulate_form(&mut dex, moves, &outline(&b.spec), Bound::Outer).is_err());
        assert!(columns(&dex).all(|(_, z)| z == 12.0), "a refusal cuts nothing");
    }
    // A rapid cuts nothing.
    let rapid = [Move { kind: MoveKind::Rapid, ..feed(p(-3.0, 0.0, 6.0), p(3.0, 0.0, 6.0)) }];
    simulate_form(&mut dex, &rapid, &outline(&b.spec), Bound::Outer).expect("a rapid");
    assert!(columns(&dex).all(|(_, z)| z == 12.0));
}

#[test]
fn a_carried_field_refuses_the_form_mill() {
    let dex = Dexel::block(-9.0, -9.0, 9.0, 9.0, 12.0, 0.9).expect("block");
    let lat = camcraft_sim::stock_sim::lattice_of_grid(&dex);
    let body = camcraft_sim::stock_sim::FieldBody::block(lat, 0.0, 12.0, camcraft_sim::stock_sim::FIELD_BAND).expect("field");
    let mut held = CarriedStock::Field(Box::new(body));
    let why = held.simulate_form(&[feed(p(0.0, 0.0, 20.0), p(0.0, 0.0, 6.0))], &outline(&bits()[0].spec), Bound::Outer).expect_err("refused");
    assert!(why.to_string().contains(camcraft_sim::stock_sim::FIELD_FORM_REFUSAL), "{why}");
}
