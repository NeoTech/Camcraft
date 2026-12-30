//! #3371: the inside cone of a form outline, and the carried history's
//! two reads of it. Provenance: our own bits and circle geometry.

use super::*;
use crate::cl::MoveKind;
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::stock_sim::carry_profile::Profile;
use camcraft_tools::form_mill::{FormPreset, FormSpec};

fn outlines() -> Vec<Arc<FormOutline>> {
    let presets = [
        FormPreset::Roundover { radius: 3.0, pilot_radius: 2.0, height: 8.0 },
        FormPreset::Cove { radius: 3.0, pilot_radius: 2.0, height: 8.0 },
        FormPreset::Ogee { radius: 2.0, radius2: 1.5, step: 0.5, pilot_radius: 1.0, height: 8.0 },
        FormPreset::VGroove { angle: 60.0, tip_radius: 0.5, diameter: 10.0, height: 12.0 },
        FormPreset::Bead { radius: 2.0, step: 1.0, pilot_radius: 2.0, height: 8.0 },
    ];
    let of = |q| {
        let s = FormSpec::from_preset(q, 0.0).expect("a preset");
        Arc::new(FormOutline::of(&Meridian::new(s.spun(), s.cutting()).expect("a meridian")).expect("an outline"))
    };
    presets.into_iter().map(of).collect()
}

#[test]
fn the_inside_cone_is_in_the_bit_and_the_bounds_hold_it() {
    let least = |ps: &[FormPiece], d: f64| ps.iter().filter(|p| d <= p.r1).map(|p| p.lift(d)).fold(f64::INFINITY, f64::min);
    for o in outlines() {
        for ps in [&o.exact, &o.outer, &o.inner] {
            assert!(ps.windows(2).all(|w| w[0].z0 <= w[1].z0), "{o:?}: the pieces stand one over the other");
        }
        for i in 0..=2000 {
            let d = o.r * f64::from(i) / 2000.0;
            let real = o.lift(d).expect("inside");
            assert!(d * o.cot >= real - 1e-9, "{o:?} at {d}: the cone is out of the bit");
            assert!(least(&o.outer, d) <= real + 1e-9, "{o:?} at {d}: outer");
            assert!(least(&o.inner, d) >= real - 1e-9, "{o:?} at {d}: inner");
        }
    }
}

/// The cone is the widest one: it touches the inner bound. The straight side
/// over the form is no reason for a steeper one.
#[test]
fn the_inside_cone_touches_the_inner_bound() {
    let drawn = |points: Vec<[f64; 3]>| {
        let s = FormSpec { preset: None, pilot_len: 0.0, points };
        Arc::new(FormOutline::of(&Meridian::new(s.spun(), s.cutting()).expect("a meridian")).expect("an outline"))
    };
    let mut all = outlines();
    // A shallow concave flare, a shallow convex one, and a step over a wall.
    all.push(drawn(vec![[0.0, 0.0, 0.0], [0.0, 1.0, -9.0], [1.0, 5.0, 0.0], [8.0, 5.0, 0.0]]));
    all.push(drawn(vec![[0.0, 0.0, 0.0], [0.0, 1.0, 8.5], [1.0, 5.0, 0.0], [8.0, 5.0, 0.0]]));
    all.push(drawn(vec![[0.0, 0.0, 0.0], [0.0, 2.0, 0.0], [3.0, 2.0, 0.0], [3.0, 5.0, 0.0], [8.0, 5.0, 0.0]]));
    for o in all {
        let least = |d: f64| o.inner.iter().filter(|p| d <= p.r1).map(|p| p.lift(d)).fold(f64::INFINITY, f64::min);
        let steepest = (1..=200_000).map(|i| o.r * f64::from(i) / 200_000.0).map(|d| least(d) / d).fold(0.0, f64::max);
        assert!(o.cot >= steepest - 1e-9 && o.cot <= steepest.max(MIN_COT) + 1e-3, "{} vs {steepest}: {o:?}", o.cot);
    }
}

#[test]
fn the_carried_history_reads_the_outline_upright_and_the_cone_sideways() {
    let m = Move {
        rotary: None, kind: MoveKind::Feed, feed: Some(500.0), arc: None, axis: None,
        from: Point3::new(-3.0, 0.5, 4.0), to: Point3::new(3.0, -1.0, 6.0),
    };
    for outline in outlines() {
        let form = FormCut { outline: Arc::clone(&outline), bound: Bound::Outer };
        let op = SimOp { moves: std::slice::from_ref(&m), radius: outline.r, ball: false, cone: Some(outline.cot), corner: None };
        let mut dex = Dexel::block(-9.0, -9.0, 9.0, 9.0, 12.0, 0.7).expect("block");
        simulate_form(&mut dex, op.moves, &outline, Bound::Outer).expect("cut");
        let profile = Profile::new(&op, m, 0.01).with_form(Some(&form));
        for k in 0..dex.nx * dex.ny {
            let q = dex.center(k % dex.nx, k / dex.nx);
            let floor = profile.floor(q.x, q.y).min(12.0);
            assert!((dex.top_at(k) - floor).abs() < 1e-9, "{q:?}: {} vs {floor}", dex.top_at(k));
            // A point that the side rays call removed is in the bit's sweep.
            for z in [4.5, 6.0, 8.0, 10.0] {
                let (d, _) = profile.cone_distance(Point3::new(q.x, q.y, z), outline.cot);
                assert!(d > 0.0 || z >= floor - 1e-6, "{q:?} z {z}: the cone is out of the sweep over {floor}");
            }
        }
        assert!(dex.col(Point2::new(0.0, 0.0)).is_some_and(|k| dex.top_at(k) < 6.0));
    }
}
