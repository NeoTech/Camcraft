//! #8738: new arcs replace runs of lines in main's finished path, and each one is
//! read in 3D against every item of the operation. Four inputs where an earlier
//! form of this change lost something against main `987cc98bce`:
//! - An item with its top under the last level, or over the holder, has no
//!   keep-out at that level. An arc came 0.0022 mm nearer to it than main's lines.
//! - The arcs were made before the blends. With Blend on, the corner arc grows with
//!   the two moves at the corner, so a long new arc beside a corner left 0.107 mm
//!   more stock on the wall than main does.
//! - Round a corner that a clamp cuts, an arc in place of the last line left up to
//!   0.0007 mm more stock on the wall past its end.
//! - In a corner with Blend, an arc in place of the lines of the blend left more than
//!   the tolerance where main is within it.
//!
//! Gate map (#8738): covers camcraft_motion::machining2d (contour_avoid,
//! contour_avoid_arcs, contour_new_arc_corners, contour_avoid_gap3,
//! contour_avoid_emit, contour_avoid_piece).
//! Provenance: our own test geometry; no vendor material.

use std::f64::consts::TAU;

use camcraft_motion::cl::Toolpath;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::machining2d::{ContourParams, Side, contour_avoid};
use camcraft_motion::tools::ToolGeom;
use camcraft_motion::verify::{AvoidItem, AvoidSpec, Cutter};

use super::contour_avoid_arcs_items::{Quad, R, arc_gap, params, prism, quad, seg_gap};

/// The holder: its radius, and its top over the tip.
const HOLDER: (f64, f64) = (16.0, 85.0);

/// `n` points on the circle about `c`, from the angle `a` over `sweep`.
fn round(c: (f64, f64), r: f64, a: f64, sweep: f64, n: usize) -> Vec<Point2> {
    let at = |k: usize| a + sweep * k as f64 / (n - 1) as f64;
    (0..n).map(at).map(|a| Point2::new(c.0 + r * a.cos(), c.1 + r * a.sin())).collect()
}

fn disc(c: (f64, f64), r: f64, n: usize) -> Vec<Point2> {
    let mut pts = round(c, r, 0.0, TAU, n + 1);
    pts.pop();
    pts
}

/// Each prism of `list` (its outline, bottom and top) for a flat end mill.
fn items(list: &[(&[Point2], f64, f64)], radius: f64) -> AvoidSpec {
    let item = |&(q, lo, hi): &(&[Point2], f64, f64)| AvoidItem { label: "item".into(), tris: prism(q, lo, hi), edges: vec![] };
    let tool = ToolGeom {
        radius,
        nose_radius: 0.0,
        flute_len: 20.0,
        shank_radius: radius,
        shank_len: 30.0,
        holder_radius: HOLDER.0,
        holder_len: 35.0,
    };
    AvoidSpec { items: list.iter().map(item).collect(), cutter: Cutter::flat(&tool), clearance: 1.0 }
}

/// The least XY distance from the flat moves at Z 0 to `q`.
fn at_the_last_level(t: &Toolpath, q: &[Point2]) -> f64 {
    at_level(t, 0.0, q)
}

/// The least XY distance from the flat moves at the height `z` to `q`.
fn at_level(t: &Toolpath, z: f64, q: &[Point2]) -> f64 {
    let flat = t.moves.iter().filter(|m| m.from.z == z && m.to.z == z);
    flat.map(|m| {
        let (a, b) = (Point2::new(m.from.x, m.from.y), Point2::new(m.to.x, m.to.y));
        m.arc.map_or_else(|| seg_gap(a, b, q), |c| arc_gap(a, b, c.center, c.ccw, q))
    })
    .fold(f64::INFINITY, f64::min)
}

/// The lines at Z 0.
fn lines(t: &Toolpath) -> usize {
    t.moves.iter().filter(|m| m.from.z == 0.0 && m.to.z == 0.0 && m.arc.is_none()).count()
}

#[test]
fn an_item_under_the_last_level_or_over_the_holder_is_no_nearer_than_on_main() {
    // A 60 mm plate, its right wall bowed out with R40 (60 facets), and a clamp on
    // that wall. Then one of two round items that are 1.64836 mm away in Z: a bolt
    // head under the last level, 1.3 mm beside the cutter, or a beam over the
    // holder, 1.3 mm beside it.
    const CLAMP: Quad = [(37.56234, -21.20770), (44.53969, -17.29406), (50.41015, -27.76009), (43.43280, -31.67373)];
    const OFF: f64 = 1.64836;
    let half = 0.75f64.asin();
    let mut ring = round((30.0 - 40.0 * half.cos(), 0.0), 40.0, -half, 2.0 * half, 61);
    ring.extend([Point2::new(-30.0, 30.0), Point2::new(-30.0, -30.0)]);
    let part = Region::new(vec![Loop::new(ring).expect("ring")]).expect("part");
    let clamp = quad(CLAMP);
    let bolt = (disc((47.250397, 26.844992), 4.0, 48), R, -12.0, -OFF);
    let beam = (disc((58.327854, 33.648663), 4.0, 48), HOLDER.0, HOLDER.1 + OFF, 99.0);
    // Main's gap for climb and for conventional.
    for (what, (item, r, lo, hi), main) in [("under", bolt, [2.098771, 2.096438]), ("over", beam, [2.098770, 2.096421])] {
        let avoid = items(&[(&clamp, 0.0, 20.0), (&item, lo, hi)], R);
        for (climb, main) in [true, false].into_iter().zip(main) {
            let p = ContourParams { stepdown: 5.0, clearance_z: 35.0, ..params(climb, 0, false) };
            let t = contour_avoid(&part, &p, &avoid).expect("the input generates");
            let gap = (at_the_last_level(&t, &item) - r).hypot(OFF);
            assert!(gap >= main - 2e-6, "{what}, climb {climb}: {gap} mm from the item, {main} on main");
            // Main posts 86 lines at this level for climb, and 4 for conventional.
            assert!(lines(&t) <= 12, "{what}, climb {climb}: {} lines", lines(&t));
        }
    }
}

#[test]
fn the_line_at_an_item_round_a_corner_leaves_the_stock_of_main() {
    // A 60 mm plate, its right wall bowed out with R100 (90 facets), at the tolerance
    // 0.1 mm. A clamp on that wall cuts the arc round the lower right corner.
    const CLAMP: Quad = [(39.32024, -35.18669), (45.12933, -29.68629), (36.87873, -20.97265), (31.06964, -26.47305)];
    let half = 0.3f64.asin();
    let mut ring = round((30.0 - 100.0 * half.cos(), 0.0), 100.0, -half, 2.0 * half, 91);
    ring.extend([Point2::new(-30.0, 30.0), Point2::new(-30.0, -30.0)]);
    // Two points of the wall 0.09 and 0.13 mm past the corner.
    let near = [0.125, 0.1875].map(|t| Point2::new(30.0 + t * (ring[1].x - ring[0].x), -30.0 + t * (ring[1].y - ring[0].y)));
    let part = Region::new(vec![Loop::new(ring).expect("ring")]).expect("part");
    let avoid = items(&[(&quad(CLAMP), 0.0, 20.0)], R);
    // Main posts 147 lines at this level for climb, and 8 for conventional.
    for climb in [true, false] {
        let p = ContourParams { stepdown: 5.0, tolerance: 0.1, ..params(climb, 0, false) };
        let t = contour_avoid(&part, &p, &avoid).expect("the input generates");
        for (q, main) in near.into_iter().zip([0.059433, 0.091649]) {
            let left = at_the_last_level(&t, &[q]) - R;
            assert!(left <= main + 1e-6, "climb {climb}: {left} mm of stock past the corner, {main} on main");
        }
        assert!(lines(&t) <= 12, "climb {climb}: {} lines", lines(&t));
    }
}

#[test]
fn a_blend_beside_a_new_arc_is_the_one_of_main() {
    // A disc R16.2 with a tab 16.8 mm wide, 8 mm flat end mill, Blend on. A clamp on
    // the round wall, and a pin in the air before the corner of the disc and the tab.
    const CLAMP: Quad = [(-26.38349, 18.36538), (-19.25604, 21.99848), (-13.80640, 11.30729), (-20.93385, 7.67420)];
    let (r, tool) = (16.208847f64, 4.0);
    let (a, b) = (2.9742216f64.atan2(15.9336351), (-12.7602278f64).atan2(9.9951643) + TAU);
    let mut ring = round((0.0, 0.0), r, a, b - a, 235);
    ring.extend([Point2::new(29.501193, -20.122162), Point2::new(35.439664, -4.387713)]);
    let part = Region::new(vec![Loop::new(ring.clone()).expect("ring")]).expect("part");
    let (clamp, pin) = (quad(CLAMP), disc((25.359332, 10.958122), 2.0, 32));
    let avoid = items(&[(&clamp, 0.0, 20.0), (&pin, -5.0, 20.0)], tool);
    // Main's stock at the first points of the round wall after the corner. Main
    // posts 207 lines at this level for climb, and 171 for conventional.
    for (climb, main, most) in [(true, [0.391330, 0.152223, 0.022012], 60), (false, [0.232814, 0.044838, 0.0], 20)] {
        let p = ContourParams {
            tool_diameter: 2.0 * tool,
            stepdown: 5.0,
            clearance_z: 35.0,
            blend_radius: Some(2.14),
            ..params(climb, 0, true)
        };
        let t = contour_avoid(&part, &p, &avoid).expect("the input generates");
        for (k, main) in [2, 4, 6].into_iter().zip(main) {
            let left = at_the_last_level(&t, &ring[k..=k]) - tool;
            assert!(left <= main + 1e-6, "climb {climb}: {left} mm of stock at point {k}, {main} on main");
        }
        assert!(lines(&t) <= most, "climb {climb}: {} lines", lines(&t));
    }
}

#[test]
fn a_new_arc_in_a_corner_leaves_no_more_than_main() {
    // A hole R30 of 72 facets, 10 mm flat end mill, Blend and 2 tabs, tolerance
    // 0.005 mm. Two pins cut the ring. At one corner of two facets main leaves
    // 0.009719 mm; an arc in place of the 5 lines of its blend left 0.011816 mm.
    const PIN: (f64, f64) = (-16.034968880855835, 20.2509978277793);
    let ring = round((0.0, 0.0), 30.0, 1.2634003349094074, TAU * 71.0 / 72.0, 72);
    let part = Region::new(vec![Loop::new(ring.clone()).expect("ring")]).expect("part");
    let (a, b) = (disc(PIN, 1.5, 20), disc((-PIN.0, -PIN.1), 1.5, 20));
    let avoid = AvoidSpec { clearance: 0.5, ..items(&[(&a, -12.0, 20.0), (&b, -12.0, 20.0)], 5.0) };
    let p = ContourParams {
        side: Side::Inside,
        tool_diameter: 10.0,
        stepdown: 5.0,
        clearance_z: 35.0,
        tolerance: 0.005,
        tab_height: 1.0,
        blend_radius: None,
        ..params(false, 2, true)
    };
    let t = contour_avoid(&part, &p, &avoid).expect("the input generates");
    let left = at_level(&t, 5.0, &ring[55..=55]) - 5.0;
    assert!(left <= 0.009720, "{left} mm of stock in the corner, 0.009719 on main");
}

#[test]
fn a_new_arc_in_a_corner_of_a_coarse_hole_leaves_no_more_than_main() {
    // The same rule at another corner: a hole R18 of 40 facets, climb, 2 tabs and
    // tolerance 0.02 mm. An arc without the rule left 0.028889 mm.
    const PIN: (f64, f64) = (-1.7780540, 13.6849744);
    let ring = round((0.0, 0.0), 18.0, 1.2634, TAU * 39.0 / 40.0, 40);
    let part = Region::new(vec![Loop::new(ring.clone()).expect("ring")]).expect("part");
    let (a, b) = (disc(PIN, 1.5, 20), disc((-PIN.0, -PIN.1), 1.5, 20));
    let avoid = AvoidSpec { clearance: 0.5, ..items(&[(&a, -12.0, 20.0), (&b, -12.0, 20.0)], 5.0) };
    let p = ContourParams {
        side: Side::Inside,
        tool_diameter: 10.0,
        stepdown: 5.0,
        clearance_z: 35.0,
        tolerance: 0.02,
        tab_height: 1.0,
        blend_radius: None,
        ..params(true, 2, true)
    };
    let t = contour_avoid(&part, &p, &avoid).expect("the input generates");
    let left = at_level(&t, 5.0, &ring[15..=15]) - 5.0;
    assert!(left <= 0.023193, "{left} mm of stock in the corner, 0.023192 on main");
}

#[test]
fn the_cuts_between_tabs_beside_an_item_are_arcs_too() {
    // A disc R20 of 240 facets with 3 tabs, and a round clamp on it. Without the arcs of
    // the cuts between the tabs the last level has 80 lines.
    let part = Region::new(vec![Loop::new(disc((0.0, 0.0), 20.0, 240)).expect("ring")]).expect("part");
    let clamp = disc((23.0 * 3.1f64.cos(), 23.0 * 3.1f64.sin()), 3.0, 40);
    let p = ContourParams { stepdown: 5.0, tolerance: 0.05, ..params(false, 3, false) };
    let t = contour_avoid(&part, &p, &items(&[(&clamp, -5.0, 20.0)], R)).expect("the input generates");
    assert!(lines(&t) <= 6, "{} lines", lines(&t));
}
