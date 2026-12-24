//! #8355: a flat floor that lies at Bottom Z is finished, also where the
//! 32-bit numbers of a mesh file put it a few ten-millionths of a
//! millimetre lower, and no tip goes under Bottom Z for it. Ground deeper
//! than that skin and still inside the tolerance is left, and said.
//! Provenance: our own synthetic pocket (the numbers of the issue).
//!
//! Gate map (#8355): covers camcraft_motion::finishing3d (depth window law,
//! lost coverage notes).

use camcraft_motion::cl::{MoveKind, NoteKind, Toolpath};
use camcraft_motion::finishing3d::{
    blend, contour, corner, flat, flow, geodesic, morphed_spiral, note_floor_left, parallel, pencil, radial, spiral,
    Finish3DParams, FinishPattern, GapLink,
};
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::machining2d::GenError;
use camcraft_motion::multiaxis::{AxisControl, flow5d, parallel5d};

/// The block's top and the pocket's depth: the file stores both heights in
/// 32 bits, and Bottom Z is the stored top less the depth in 64 bits.
const TOP: f64 = 25.4;
const DEEP: f64 = 9.18;

fn stored(v: f64) -> f64 {
    f64::from(v as f32)
}

fn bottom() -> f64 {
    stored(TOP) - DEEP
}

fn quad(p: [(f64, f64, f64); 4]) -> [Triangle; 2] {
    let [a, b, c, d] = p.map(|(x, y, z)| Point3::new(x, y, z));
    [Triangle::new(a, b, c), Triangle::new(a, c, d)]
}

/// A 30 mm block with an open 20 mm pocket, its floor at `z`.
fn pocket(z: f64) -> Vec<Triangle> {
    let top = stored(TOP);
    let o = [(0.0, 0.0), (30.0, 0.0), (30.0, 30.0), (0.0, 30.0)];
    let n = [(5.0, 5.0), (25.0, 5.0), (25.0, 25.0), (5.0, 25.0)];
    let mut f = Vec::new();
    for k in 0..4 {
        let ((x, y), (u, v), (p, q), (s, t)) = (o[k], o[(k + 1) % 4], n[k], n[(k + 1) % 4]);
        f.extend(quad([(x, y, 0.0), (u, v, 0.0), (u, v, top), (x, y, top)]));
        f.extend(quad([(x, y, top), (u, v, top), (s, t, top), (p, q, top)]));
        f.extend(quad([(p, q, top), (s, t, top), (s, t, z), (p, q, z)]));
    }
    f.extend(quad(n.map(|(x, y)| (x, y, z))));
    f.extend(quad([(0.0, 30.0, 0.0), (30.0, 30.0, 0.0), (30.0, 0.0, 0.0), (0.0, 0.0, 0.0)]));
    f
}

/// An open 20 mm pad at `z` on a 1 mm grid: its rim seeds the geodesic rings.
fn pad(z: f64) -> Vec<Triangle> {
    let at = |i: i32| f64::from(i) + 5.0;
    (0..400).flat_map(|k| {
        let (x, y) = (at(k / 20), at(k % 20));
        quad([(x, y, z), (x + 1.0, y, z), (x + 1.0, y + 1.0, z), (x, y + 1.0, z)])
    }).collect()
}

fn params(pattern: FinishPattern, bottom_z: f64) -> Finish3DParams {
    Finish3DParams {
        pattern,
        stepover: Some(1.0),
        tool_diameter: 6.0,
        tolerance: 0.02,
        chord_tolerance: None,
        clearance_z: 40.0,
        retract_z: None,
        gap_link: GapLink::Jump,
        top_z: stored(TOP),
        bottom_z,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        waterlines: true,
    }
}

type Pass = fn(&[Triangle], &Finish3DParams) -> Result<Toolpath, GenError>;

fn along_x(f: &[Triangle], p: &Finish3DParams) -> Result<Toolpath, GenError> {
    flow(f, p, &|_| (1.0, 0.0))
}

/// Cut length over the middle of the floor, at the floor's height.
fn on_floor(t: &Toolpath) -> f64 {
    let mid = |q: Point3| (8.5..21.5).contains(&q.x) && (8.5..21.5).contains(&q.y) && q.z < bottom() + 0.01;
    t.moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && mid(m.from) && mid(m.to))
        .map(|m| (m.to.x - m.from.x).hypot(m.to.y - m.from.y))
        .sum()
}

fn lowest(t: &Toolpath) -> f64 {
    t.moves.iter().map(|m| m.to.z).fold(f64::INFINITY, f64::min)
}

#[test]
fn every_pattern_that_cuts_floors_cuts_the_one_a_32_bit_file_puts_under_bottom_z() {
    let ground = stored(TOP - DEEP);
    let under = bottom() - ground;
    assert!(under > 2e-7 && under < 4e-7, "the case of the issue: {under:e}");
    let runs: [(&str, FinishPattern, Pass); 12] = [
        ("parallel", FinishPattern::Parallel, parallel),
        ("crossed", FinishPattern::ParallelMulti, parallel),
        ("scallop", FinishPattern::Scallop, parallel),
        ("steep-shallow", FinishPattern::SteepShallow, parallel),
        ("radial", FinishPattern::Radial, radial),
        ("spiral", FinishPattern::Spiral, spiral),
        ("morphed spiral", FinishPattern::MorphSpiral, morphed_spiral),
        ("contour", FinishPattern::Contour, contour),
        ("flat", FinishPattern::Flat, flat),
        ("blend", FinishPattern::Blend, blend),
        ("flow", FinishPattern::Flow, along_x),
        ("geodesic", FinishPattern::Geodesic, geodesic),
    ];
    for (name, pattern, pass) in runs {
        let model = if pattern == FinishPattern::Geodesic { pad } else { pocket };
        let exact = pass(&model(bottom()), &params(pattern, bottom())).expect(name);
        let got = pass(&model(ground), &params(pattern, bottom())).unwrap_or_else(|e| panic!("{name}: {e}"));
        let (want, cut) = (on_floor(&exact), on_floor(&got));
        assert!(want > 50.0, "{name}: the twin whose floor is exact is cut: {want}");
        assert!((cut - want).abs() < 0.02 * want, "{name}: {cut} mm on the floor, {want} mm on its exact twin");
        assert!(lowest(&got) >= bottom() - 1e-12, "{name}: a tip at {} under Bottom Z {}", lowest(&got), bottom());
    }
}

#[test]
fn the_corners_of_that_floor_are_cut_at_bottom_z() {
    let runs: [(&str, FinishPattern, Pass); 2] =
        [("pencil", FinishPattern::Pencil, pencil), ("corner", FinishPattern::Corner, corner)];
    for (name, pattern, pass) in runs {
        let got = pass(&pocket(stored(TOP - DEEP)), &params(pattern, bottom())).unwrap_or_else(|e| panic!("{name}: {e}"));
        let along: f64 = got
            .moves
            .iter()
            .filter(|m| m.kind == MoveKind::Feed && m.to.z < bottom() + 1e-9 && m.from.z < bottom() + 1e-9)
            .map(|m| (m.to.x - m.from.x).hypot(m.to.y - m.from.y))
            .sum();
        assert!(along > 50.0, "{name}: {along} mm along the floor's corners");
        assert!(lowest(&got) >= bottom() - 1e-12, "{name}: a tip at {}", lowest(&got));
    }
}

/// The 5-axis kinds pose the same raster, so they cut that floor too.
#[test]
fn the_5_axis_raster_and_flow_cut_that_floor_at_bottom_z() {
    let runs: [(&str, Pass); 2] = [
        ("5-axis parallel", |f, p| parallel5d(f, p, &AxisControl::default(), None)),
        ("5-axis flow", |f, p| flow5d(f, p, &AxisControl::default(), None)),
    ];
    for (name, pass) in runs {
        let p = params(FinishPattern::Parallel, bottom());
        let want = on_floor(&pass(&pocket(bottom()), &p).expect(name));
        let got = pass(&pocket(stored(TOP - DEEP)), &p).expect(name);
        assert!(want > 50.0 && (on_floor(&got) - want).abs() < 0.02 * want, "{name}: {} mm for {want} mm", on_floor(&got));
        assert!(lowest(&got) >= bottom() - 1e-9, "{name}: a tip at {}", lowest(&got));
    }
}

/// The skin is no licence: ground lower than it is left, whatever the
/// tolerance, and nothing under Bottom Z is cut at any distance.
#[test]
fn no_tip_goes_under_bottom_z_at_any_distance_of_the_floor() {
    let p = params(FinishPattern::Parallel, bottom());
    for (under, cut) in [(0.0, true), (0.9e-7, true), (1.1e-7, true), (5e-6, true), (1.0e-5, true), (2e-5, false), (1e-3, false), (0.019, false), (0.5, false)] {
        let t = parallel(&pocket(bottom() - under), &p).expect("the block's top is cut");
        assert_eq!(on_floor(&t) > 50.0, cut, "a floor {under:e} under Bottom Z: {} mm", on_floor(&t));
        // The float skin of before (1e-7) is the most any tip may have.
        assert!(lowest(&t) >= bottom() - 1e-7, "a floor {under:e} under: a tip at {:e} under", bottom() - lowest(&t));
    }
}

fn noted(under: f64, p: &Finish3DParams, area: Option<&Region>) -> Toolpath {
    let model = pocket(bottom() - under);
    let mut t = parallel(&model, p).expect("path");
    let moves = t.moves.clone();
    note_floor_left(&mut t, &model, p, area);
    assert_eq!(t.moves, moves, "a note moves nothing");
    t
}

fn said(t: &Toolpath) -> Option<&String> {
    t.notes.iter().find(|n| n.contains("under Bottom Z"))
}

#[test]
fn level_ground_inside_the_tolerance_that_is_left_is_a_lost_coverage_note() {
    let p = params(FinishPattern::Parallel, bottom());
    let t = noted(0.012, &p, None);
    let note = said(&t).expect("the floor left standing is named");
    assert!(note.contains("2 flat facet(s)") && note.contains("0.012000 mm"), "{note}");
    assert_eq!(t.note_kind(note), NoteKind::LostCoverage);
    // Cut ground, and ground outside the depths asked for, are not lost.
    for under in [0.0, 3e-7, 0.03, 2.0] {
        assert_eq!(said(&noted(under, &p, None)), None, "a floor {under:e} under Bottom Z");
    }
    // Nor is a floor that this pattern never cuts, or that the path is clipped away from.
    let rings = Finish3DParams { pattern: FinishPattern::Waterline, ..p };
    assert_eq!(said(&noted(0.012, &rings, None)), None);
    let square = |lo: f64, hi: f64| {
        let l = [(lo, lo), (hi, lo), (hi, hi), (lo, hi)].map(|(x, y)| Point2::new(x, y));
        Region::new(vec![Loop::new(l.to_vec()).expect("loop")]).expect("square")
    };
    assert_eq!(said(&noted(0.012, &p, Some(&square(-3.0, 3.0)))), None, "outside the area");
    assert!(said(&noted(0.012, &p, Some(&square(4.0, 26.0)))).is_some(), "inside the area");
}

#[test]
fn a_covered_floor_is_not_called_left() {
    // A roof over the whole pocket: the ball could never plunge there.
    let mut model = pocket(bottom() - 0.012);
    model.extend(quad([(-5.0, -5.0, 30.0), (35.0, -5.0, 30.0), (35.0, 35.0, 30.0), (-5.0, 35.0, 30.0)]));
    let p = params(FinishPattern::Parallel, bottom());
    let mut t = Toolpath::default();
    note_floor_left(&mut t, &model, &p, None);
    assert!(t.notes.is_empty() && t.lost.is_empty(), "{:?}", t.notes);
}
