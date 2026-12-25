//! #8925: a whole-model 2D Contour of two bodies cuts the rings of two depth
//! bands in a different order. The ridge that a vertical lead-in left in the
//! first band is stepped over in the second one, whatever ring comes first.
//!
//! Provenance: our own meshes and axial engagement check; no vendor material
//! consulted.
//!
//! Gate map: covers camcraft_motion::machining2d (contour, contour_avoid_emit, contour_ridge, contour_whole, contour_avoid_whole).

use std::ops::Range;

use camcraft_motion::approach::Approach;
use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geometry::{Point3, Triangle, slice};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour_whole_bodies, contour_whole_bodies_with_avoid};
use camcraft_motion::tools::ToolGeom;
use camcraft_motion::verify::{AvoidItem, AvoidSpec, Cutter};

pub(super) const TOP: f64 = 25.0;
pub(super) const STEP: f64 = 5.0;
pub(super) const R: f64 = 5.0;
pub(super) const EACH_ARM: [Option<Entry3D>; 5] = [None, Some(Entry3D::Plunge), Some(Entry3D::Arc), Some(Entry3D::Ramp), Some(Entry3D::Helix)];

fn quad(f: &mut Vec<Triangle>, p: [Point3; 4]) {
    f.push(Triangle::new(p[0], p[1], p[2]));
    f.push(Triangle::new(p[0], p[2], p[3]));
}

fn sq(cx: f64, h: f64, z: f64) -> [Point3; 4] {
    [(-h, -h), (h, -h), (h, h), (-h, h)].map(|(x, y)| Point3::new(cx + x, y, z))
}

/// Square steps around `(cx, 0)` from `z0` up: `(half width, top Z)`.
pub(super) fn stepped(cx: f64, mut z0: f64, steps: &[(f64, f64)]) -> Vec<Triangle> {
    let mut f = Vec::new();
    let b = sq(cx, steps[0].0, z0);
    quad(&mut f, [b[0], b[3], b[2], b[1]]);
    for (k, &(h, top)) in steps.iter().enumerate() {
        let (lo, hi) = (sq(cx, h, z0), sq(cx, h, top));
        for i in 0..4 {
            let n = (i + 1) % 4;
            quad(&mut f, [lo[i], lo[n], hi[n], hi[i]]);
        }
        match steps.get(k + 1) {
            Some(&(inner, _)) => {
                let q = sq(cx, inner, top);
                for i in 0..4 {
                    let n = (i + 1) % 4;
                    quad(&mut f, [hi[i], hi[n], q[n], q[i]]);
                }
            }
            None => quad(&mut f, hi),
        }
        z0 = top;
    }
    f
}

/// The bodies of the issue: a tower, and a boss on a base that starts the
/// second band at Z 10. `tower_x` and `base_x` are their centers.
pub(super) fn bodies(tower_x: f64, base_x: f64) -> (Vec<Triangle>, [Range<usize>; 2]) {
    let mut f = stepped(tower_x, 0.0, &[(10.0, TOP)]);
    let n = f.len();
    f.extend(stepped(base_x, 0.0, &[(20.0, 10.0), (10.0, TOP)]));
    let all = f.len();
    (f, [0..n, n..all])
}

pub(super) fn params(height: f64, pass: Link, transition: Option<Entry3D>) -> ContourParams {
    ContourParams {
        tool_diameter: 2.0 * R,
        stock_to_leave: 0.0,
        clearance_z: TOP + 10.0,
        retract_z: TOP + 5.0,
        top_z: TOP,
        bottom_z: 0.0,
        stepdown: STEP,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::Linear { length: 6.0 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 5.0,
        tab_height: 1.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links {
            level: Link::Clearance,
            pass,
            transition,
            approach: Approach { center_cutting: true, lead_height: height, ..Approach::DEFAULT },
            ..Links::PLANAR
        },
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

/// An item far from each cut: the path goes through the "Do not touch" emitter.
pub(super) fn far_item() -> AvoidSpec {
    AvoidSpec {
        items: vec![AvoidItem { label: "clamp".into(), tris: stepped(200.0, 0.0, &[(5.0, TOP)]), edges: vec![] }],
        cutter: Cutter::flat(&ToolGeom {
            radius: R,
            nose_radius: 0.0,
            flute_len: 35.0,
            shank_radius: R,
            shank_len: 20.0,
            holder_radius: 10.0,
            holder_len: 20.0,
        }),
        clearance: 1.0,
    }
}

/// Both emitters over the same two bodies.
pub(super) fn paths(tower_x: f64, base_x: f64, p: &ContourParams) -> [(&'static str, Toolpath); 2] {
    let (f, b) = bodies(tower_x, base_x);
    let top = slice::slice(&f, TOP - 1e-3).unwrap();
    let plain = contour_whole_bodies(&top, &f, &b, p).unwrap();
    let (avoid, _) = contour_whole_bodies_with_avoid(&top, &f, &b, p, &far_item(), &mut Ok).unwrap();
    [("plain", plain), ("avoid", avoid)]
}

/// The deepest bite of the feeds and of the rapids, 0.05 mm inside the tool
/// radius on a 0.4 mm grid, with its place.
pub(super) fn bites(t: &Toolpath) -> [(f64, String); 2] {
    let (cell, r) = (0.4, R - 0.05);
    let (x0, y0, nx, ny) = (-100.0, -45.0, 420_usize, 225_usize);
    let mut top = vec![TOP; nx * ny];
    let mut worst = [(0.0_f64, String::new()), (0.0_f64, String::new())];
    for m in &t.moves {
        let slot = usize::from(m.kind == MoveKind::Rapid);
        for (a, b) in m.segments3(0.0002) {
            let len = (b.x - a.x).hypot(b.y - a.y).hypot(b.z - a.z);
            let steps = (len / (cell * 0.5)).ceil().max(1.0) as usize;
            for s in 0..=steps {
                let u = s as f64 / steps as f64;
                let (px, py, pz) = (a.x + u * (b.x - a.x), a.y + u * (b.y - a.y), a.z + u * (b.z - a.z));
                if pz >= TOP {
                    continue;
                }
                let span = |c: f64, o: f64, n: usize| (((c - r - o) / cell).floor().max(0.0) as usize)..((((c + r - o) / cell).ceil() as usize).min(n));
                for j in span(py, y0, ny) {
                    for i in span(px, x0, nx) {
                        let (cx, cy) = (x0 + (i as f64 + 0.5) * cell, y0 + (j as f64 + 0.5) * cell);
                        let h = &mut top[j * nx + i];
                        if (cx - px).powi(2) + (cy - py).powi(2) <= r * r && pz < *h {
                            if *h - pz > worst[slot].0 {
                                worst[slot] = (*h - pz, format!("{:?} at ({px:.2}, {py:.2}, {pz:.2})", m.kind));
                            }
                            *h = pz;
                        }
                    }
                }
            }
        }
    }
    worst
}

pub(super) fn assert_safe(label: &str, t: &Toolpath) {
    let [feed, rapid] = bites(t);
    assert!(feed.0 <= STEP + 1e-3, "{label}: {:.3} mm deep, {}; notes {:?}", feed.0, feed.1, t.notes);
    assert!(rapid.0 <= 1e-3, "{label}: rapid {:.3} mm into stock, {}; notes {:?}", rapid.0, rapid.1, t.notes);
}

/// The planes that the dives at the tower stop at.
fn tower_dives(t: &Toolpath, tower_x: f64) -> Vec<f64> {
    t.moves.iter().filter(|m| m.kind == MoveKind::Plunge && (m.to.x - tower_x).abs() < 25.0).map(|m| m.to.z).collect()
}

/// The rows of the issue: 6.000 and 7.054 mm deep at a stepdown of 5 mm.
#[test]
fn a_ring_that_comes_second_in_a_later_band_steps_over_its_ridge() {
    for pass in [Link::Retract, Link::Clearance, Link::KeepDown] {
        for transition in [None, Some(Entry3D::Plunge)] {
            for height in [2.0, 4.0] {
                for (word, t) in paths(-60.0, 30.0, &params(height, pass, transition)) {
                    let label = format!("{word} {pass:?} {transition:?} height {height}");
                    assert_safe(&label, &t);
                    let dives = tower_dives(&t, -60.0);
                    for z in [20.0, 15.0, 10.0, 5.0, 0.0] {
                        assert!(dives.iter().any(|d| (d - (z + height)).abs() < 1e-9), "{label}: no dive stops {height} mm over Z{z}: {dives:?}");
                    }
                }
            }
        }
    }
}

/// An arc, a ramp or a helix lands on the plane with a flat lead-in, so it
/// stands down over the ridge, by name.
#[test]
fn no_transition_lands_on_the_ridge_of_an_earlier_band() {
    for pass in [Link::Retract, Link::KeepDown] {
        for transition in [Entry3D::Arc, Entry3D::Ramp, Entry3D::Helix] {
            for height in [2.0, 4.0] {
                for (word, t) in paths(-60.0, 30.0, &params(height, pass, Some(transition))) {
                    assert_safe(&format!("{word} {pass:?} {transition:?} height {height}"), &t);
                }
            }
        }
    }
}

/// Bodies 15 mm apart, where the lead-in of the base comes over the ridge of
/// the tower. The dive that stands in for the asked entry stops at the
/// height, also where a level above an arc, a ramp or a helix gives the
/// height up (#8367).
#[test]
fn the_dive_over_a_ridge_stops_at_the_height_whatever_entry_is_asked() {
    for transition in [Entry3D::Arc, Entry3D::Ramp, Entry3D::Helix] {
        for height in [2.0, 4.0, 6.0] {
            for (word, t) in paths(-45.0, 0.0, &params(height, Link::Retract, Some(transition))) {
                assert_safe(&format!("{word} {transition:?} height {height}"), &t);
            }
        }
    }
}

/// The controls: the bodies in exchanged places, and no lead-in height. The
/// second ring keeps its flat link where no ridge stands under its lead-in.
#[test]
fn the_exchanged_bodies_and_no_height_keep_one_stepdown() {
    for transition in EACH_ARM {
        for (word, t) in paths(30.0, -60.0, &params(4.0, Link::Clearance, transition)) {
            assert_safe(&format!("{word} exchanged {transition:?}"), &t);
        }
        for (word, t) in paths(-60.0, 30.0, &params(0.0, Link::Clearance, transition)) {
            assert_safe(&format!("{word} height 0 {transition:?}"), &t);
            assert!(!t.notes.iter().any(|n| n.contains("left a ridge there")), "{word}: {:?}", t.notes);
        }
    }
}
