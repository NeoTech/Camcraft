//! #10284: with a stock to leave of 0, a flat floor that lies between two
//! stepdowns under the first one is cut to its height, on the band of
//! that floor only, in every 3D Pocket ladder; a floor that the tool
//! cannot enter is left and named, and never refuses the operation.
//! Provenance: our own fixtures (blocks and pads). No vendor mesh.
//!
//! Gate map (#10284): covers camcraft_motion::machining3d (deep_floors,
//! floor_levels, ladder).

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle, slice::project};
use camcraft_motion::links::Link;
use camcraft_motion::machining2d::{GenError, PassStart, PocketStrategy};
use camcraft_motion::machining3d::{
    Entry3D, FLOORS_LEFT, FLOORS_OVER, LEDGES_LEFT, NO_LEVEL_ON_MODEL, OpenStock, Pocket3DParams, SKIPPED_LEVELS, pocket3d, pocket3d_air_split, pocket3d_offset,
    pocket3d_offset_with_rest, pocket3d_open_prev, pocket3d_trochoidal, pocket3d_with_rest,
};
use camcraft_motion::verify::Warning;

use super::blind_floor::{block, first_gouge, params, silent};

/// The tool radius of `params`, and the half-width of the hole of `block`.
pub(super) const R: f64 = 3.0;
const HOLE: f64 = 8.0;
const BOTTOM: f64 = -15.0;

type Run = Result<Toolpath, GenError>;

/// The feed length (mm) at the plane `z`, of the feeds that end where `at`.
pub(super) fn lap(t: &Toolpath, z: f64, at: impl Fn(Point3) -> bool) -> f64 {
    t.moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && (m.to.z - z).abs() < 1e-7 && (m.from.z - z).abs() < 1e-7 && at(m.to))
        .map(|m| (m.to.x - m.from.x).hypot(m.to.y - m.from.y))
        .sum()
}

pub(super) fn any(_: Point3) -> bool {
    true
}

/// How near the feeds at the plane `z` come to the hole's four corners.
fn corner_gap(t: &Toolpath, z: f64) -> f64 {
    let c = HOLE - R;
    [(c, c), (-c, c), (c, -c), (-c, -c)]
        .into_iter()
        .map(|(x, y)| {
            t.moves.iter().filter(|m| (m.to.z - z).abs() < 1e-7).map(|m| (m.to.x - x).hypot(m.to.y - y)).fold(f64::INFINITY, f64::min)
        })
        .fold(0.0, f64::max)
}

/// The part's silhouette and a blind hole with its floor at Z-8, between
/// the planes -5 and -10 (and -7.5 of a rest pass) of a 5 mm stepdown.
#[test]
fn a_floor_between_two_planes_is_cut_to_height_in_every_ladder() {
    let f = block(8.0);
    let region = project(&f, 64).expect("silhouette");
    let run = |name: &str, p: &Pocket3DParams| -> Run {
        match name {
            "rest" => pocket3d_with_rest(&f, &region, p).map(|r| r.0),
            "shell" => pocket3d_offset(&f, &region, p),
            "shell rest" => pocket3d_offset_with_rest(&f, &region, p).map(|r| r.0),
            "trochoidal" => pocket3d_trochoidal(&f, &region, p, false, None, None),
            "open stock" => pocket3d_open_prev(&f, &region, Some(OpenStock::prism(&region)), p, None),
            _ => pocket3d(&f, &region, p),
        }
    };
    use PocketStrategy::{Adaptive, Auto, OffsetRings, Waterline, Zigzag};
    for (name, strategy) in [
        ("plain", Zigzag), ("plain", Waterline), ("plain", OffsetRings), ("plain", Auto), ("plain", Adaptive),
        ("trochoidal", Adaptive), ("rest", OffsetRings), ("shell", OffsetRings), ("shell rest", Zigzag), ("open stock", OffsetRings),
    ] {
        for equal_steps in [false, true] {
            let mut p = params(Entry3D::Helix, strategy, 5.5, BOTTOM);
            p.links.approach.equal_steps = equal_steps;
            let tag = format!("{name} {strategy:?} equal {equal_steps}");
            let t = run(name, &p).unwrap_or_else(|e| panic!("{tag}: {e}"));
            assert!(lap(&t, -8.0, any) > 0.0, "{tag}: no level at the floor");
            // The rings, the rows' boundary pass and the lanes reach the
            // hole's wall at the floor; the Adaptive plans round a corner.
            let near = if strategy == Adaptive { 0.6 } else { 0.05 };
            assert!(corner_gap(&t, -8.0) <= near, "{tag}: the floor's corner keeps stock, {} mm", corner_gap(&t, -8.0));
            assert!(t.moves.iter().all(|m| m.to.z >= -8.0), "{tag}: a move under the floor");
            assert_eq!(first_gouge(&t, 8.0), None, "{tag}");
            assert_eq!(silent(&f, &region, &t), Vec::<Warning>::new(), "{tag}");
        }
    }
}

/// A closed box `x0..x1`, `y0..y1`, `z0..z1`, its top face at `tops` (one
/// height per corner, for a floor that rounding left out of level).
pub(super) fn pad([x0, y0, x1, y1]: [f64; 4], z0: f64, tops: [f64; 4]) -> Vec<Triangle> {
    let p = Point3::new;
    let lo = [p(x0, y0, z0), p(x1, y0, z0), p(x1, y1, z0), p(x0, y1, z0)];
    let hi = [p(x0, y0, tops[0]), p(x1, y0, tops[1]), p(x1, y1, tops[2]), p(x0, y1, tops[3])];
    let mut f = vec![
        Triangle::new(hi[0], hi[1], hi[2]), Triangle::new(hi[0], hi[2], hi[3]),
        Triangle::new(lo[0], lo[2], lo[1]), Triangle::new(lo[0], lo[3], lo[2]),
    ];
    for (i, j) in [(0, 1), (1, 2), (2, 3), (3, 0)] {
        f.push(Triangle::new(lo[i], lo[j], hi[j]));
        f.push(Triangle::new(lo[i], hi[j], hi[i]));
    }
    f
}

/// A block, its top at Z-7.5 with a fall of 0.0000011 mm along X: too little
/// to matter, too much for the flat floor that a ladder cuts to height.
pub(super) fn no_flat_top() -> Vec<Triangle> {
    pad([-20.0, -20.0, 20.0, 20.0], -20.0, [-7.5, -7.5 - 1.1e-6, -7.5 - 1.1e-6, -7.5])
}

pub(super) fn rect(x: f64, y: f64) -> Region {
    let p = Point2::new;
    Region::new(vec![Loop::new(vec![p(0.0, 0.0), p(x, 0.0), p(x, y), p(0.0, y)]).unwrap()]).unwrap()
}

/// A floor at Z-14, 90 x 40, with a pad 20 x 20 whose top is `tops`.
pub(super) fn floor_and_pad(tops: [f64; 4]) -> Vec<Triangle> {
    let mut f = pad([0.0, 0.0, 90.0, 40.0], -20.0, [-14.0; 4]);
    f.extend(pad([10.0, 10.0, 30.0, 30.0], -14.0, tops));
    f
}

/// How far `q` is from the pad's top, in plan.
fn off_pad(q: Point3) -> f64 {
    let out = |v: f64| (10.0 - v).max(v - 30.0).max(0.0);
    out(q.x).hypot(out(q.y))
}

/// Within the pad's top grown by the tool radius.
pub(super) fn by_the_pad(q: Point3) -> bool {
    off_pad(q) <= R + 1e-3
}

#[test]
fn the_level_of_a_deep_floor_stays_on_its_band() {
    let p = params(Entry3D::Helix, PocketStrategy::OffsetRings, 5.0, -14.0);
    let f = floor_and_pad([-8.0; 4]);
    // The shell's Z-5 level dips to the pad's top from two radii off it.
    for (ladder, reach) in [(pocket3d as fn(&[Triangle], &Region, &Pocket3DParams) -> Run, R), (pocket3d_offset, 2.0 * R)] {
        let t = ladder(&f, &rect(90.0, 40.0), &p).expect("plan");
        assert!(lap(&t, -8.0, by_the_pad) > 0.0, "the pad's top is cut");
        assert_eq!(lap(&t, -8.0, |q| off_pad(q) > reach + 1e-3), 0.0, "Z-8 laps the floor away from the pad");
        assert!(lap(&t, -10.0, |q| !by_the_pad(q)) > 0.0, "Z-10 keeps its lap");
        let t = ladder(&f, &rect(90.0, 40.0), &Pocket3DParams { stock_to_leave: 0.3, ..p }).expect("plan");
        assert_eq!(lap(&t, -8.0, by_the_pad), 0.0, "a stock to leave stays on the pad");
        assert!(lap(&t, -7.7, by_the_pad) > 0.0);
        let t = ladder(&f, &rect(90.0, 40.0), &Pocket3DParams { bottom_z: -12.0, ..p }).expect("plan");
        assert!(lap(&t, -8.0, by_the_pad) > 0.0 && t.moves.iter().all(|m| m.to.z >= -12.0), "a floor under Bottom Z is cut");
    }
}

/// Heights beside the plane Z-10, as an STL's 32-bit numbers and a turned
/// setup give them. A top a hair over the plane is not in that plane's
/// cut, so it needs its band - and no second lap of the plane. A top a
/// hair under it is cut to the last posted digit by the plane, and so is
/// one that the plane's material check does not tell from it.
#[test]
fn a_floor_a_hair_beside_a_plane_costs_no_second_lap() {
    let p = params(Entry3D::Helix, PocketStrategy::OffsetRings, 5.0, -14.0);
    let run = |tops: [f64; 4]| pocket3d(&floor_and_pad(tops), &rect(90.0, 40.0), &p).expect("plan");
    for up in [2e-6, 5e-6, 9e-4] {
        let t = run([-10.0 + up; 4]);
        assert!(lap(&t, -10.0 + up, by_the_pad) > 0.0, "{up}: the pad's top is cut");
        assert_eq!(lap(&t, -10.0 + up, |q| !by_the_pad(q)), 0.0, "{up}: a second lap");
        assert_eq!(lap(&t, -10.0, |q| off_pad(q) == 0.0), 0.0, "{up}: the plane goes round the pad");
    }
    let near = |t: &Toolpath| -> f64 {
        let level = |z: f64| (z + 10.0).abs() < 2e-3;
        t.moves.iter().filter(|m| m.kind == MoveKind::Feed && level(m.from.z) && level(m.to.z)).map(|m| (m.to.x - m.from.x).hypot(m.to.y - m.from.y)).sum()
    };
    let plain = near(&run([-10.0; 4]));
    for down in [-4e-7, 4e-7, 5e-6, 9e-4] {
        let t = run([-10.0 - down; 4]);
        assert_eq!(near(&t), plain, "{down}: a pass that no posted digit tells from the plane");
    }
    // The first plane too (Z-5), and a top out of level by rounding: one
    // level, at its highest corner.
    let near5 = |t: &Toolpath| lap(t, -5.0, any) + lap(t, -5.0 + 4e-7, any);
    assert_eq!(near5(&run([-5.0 + 4e-7; 4])), near5(&run([-5.0; 4])), "a second lap of the first plane");
    let first = run([-5.0 + 2e-6; 4]);
    assert_eq!(lap(&first, -5.0 + 2e-6, |q| !by_the_pad(q)), 0.0, "a second lap of the first plane");
    let turned = run([-8.0, -8.0 - 3e-7, -8.0 + 4e-7, -8.0 + 1e-7]);
    let levels: std::collections::BTreeSet<u64> =
        turned.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.from.z == m.to.z && (m.to.z + 8.0).abs() < 1e-3).map(|m| m.to.z.to_bits()).collect();
    assert_eq!(levels.into_iter().map(f64::from_bits).collect::<Vec<_>>(), [-8.0 + 4e-7]);
}

/// A tool that is not centre-cutting has no way down onto a small pad in
/// the middle of the stock. That floor is left and named with what stays;
/// the wide one is cut, and the operation is no refusal, as before #10284.
#[test]
fn a_floor_that_the_tool_cannot_enter_is_left_and_named() {
    let mut f = floor_and_pad([-8.0; 4]);
    f.extend(pad([60.0, 18.0, 60.2, 18.2], -14.0, [-9.9; 4]));
    let mut p = params(Entry3D::Helix, PocketStrategy::OffsetRings, 5.0, -14.0);
    p.links.approach.center_cutting = false;
    let t = pocket3d(&f, &rect(90.0, 40.0), &p).expect("one small floor does not refuse the operation");
    assert_eq!(lap(&t, -9.9, any), 0.0, "the small floor is left");
    assert!(lap(&t, -8.0, by_the_pad) > 0.0, "the wide floor is cut");
    let said: Vec<_> = t.notes.iter().filter(|n| n.contains("flat floors")).collect();
    assert_eq!(said, [&format!("{FLOORS_LEFT}: Z-9.9 (up to 4.9 mm can stay)")]);
    assert!(t.is_chained() && t.all_finite());
    // The tool that can plunge cuts both, and nothing is named.
    p.links.approach.center_cutting = true;
    let t = pocket3d(&f, &rect(90.0, 40.0), &p).expect("plan");
    assert!(lap(&t, -9.9, any) > 0.0 && lap(&t, -8.0, any) > 0.0);
    assert!(!t.notes.iter().any(|n| n.contains("flat floors")), "{:?}", t.notes);
}

/// A model with very many small flats (a relief) still generates: the
/// largest 100 heights get their level, and the rest are counted.
#[test]
fn many_small_floors_are_counted_and_never_refused() {
    let mut f = pad([0.0, 0.0, 90.0, 40.0], -20.0, [-14.0; 4]);
    for k in 0..130 {
        let (x, y) = (2.0 + 6.5 * f64::from(k % 13), 2.0 + 3.6 * f64::from(k / 13));
        let side = if (50..80).contains(&k) { 1.0 } else { 2.0 };
        f.extend(pad([x, y, x + side, y + side], -14.0, [-5.1 - 0.03 * f64::from(k); 4]));
    }
    let p = params(Entry3D::Plunge, PocketStrategy::Zigzag, 5.0, -14.0);
    let t = pocket3d(&f, &rect(90.0, 40.0), &p).expect("a refusal of a part that was cut before");
    let said: Vec<_> = t.notes.iter().filter(|n| n.starts_with(FLOORS_OVER)).collect();
    assert_eq!(said, [&format!("{FLOORS_OVER}: 30 more flat floor heights can keep up to one stepdown of stock")]);
    assert_eq!(lap(&t, -5.1 - 0.03 * 60.0, any), 0.0, "a small one gives way");
    for k in [0.0, 129.0] {
        assert!(lap(&t, -5.1 - 0.03 * k, any) > 0.0, "a large one is cut");
    }
}

/// A slot narrower than the tool, its floor at Z-8 between two planes, in
/// a part whose top is at Z-6. The slot's floor is named with the skipped
/// levels, and it does not turn the run into one that misses the model
/// (#6124, which the application refuses).
#[test]
fn a_floor_narrower_than_the_tool_is_named_as_a_skipped_level() {
    let mut f = pad([0.0, 0.0, 90.0, 40.0], -20.0, [-8.0; 4]);
    f.extend(pad([0.0, 0.0, 43.0, 40.0], -8.0, [-6.0; 4]));
    f.extend(pad([47.0, 0.0, 90.0, 40.0], -8.0, [-6.0; 4]));
    let p = params(Entry3D::Helix, PocketStrategy::OffsetRings, 5.0, -20.0);
    let t = pocket3d(&f, &rect(90.0, 40.0), &p).expect("plan");
    assert!(lap(&t, -6.0, any) > 0.0, "the two tops are cut to height");
    assert!(t.notes.iter().any(|n| n.starts_with(SKIPPED_LEVELS) && n.ends_with("levels: Z-8")), "{:?}", t.notes);
    assert!(!t.notes.iter().any(|n| n.starts_with(NO_LEVEL_ON_MODEL)), "{:?}", t.notes);
}

/// The rotary wrap's ladder keeps the plain level law: a flat face there
/// is a turned skin.
#[test]
fn the_air_split_ladder_finds_no_deep_floor() {
    let (f, p) = (block(8.0), params(Entry3D::Plunge, PocketStrategy::Waterline, 5.0, BOTTOM));
    let region = project(&f, 64).expect("silhouette");
    let t = pocket3d_air_split(&f, &region, &region, 100.0, None, &p).expect("plan");
    assert!(lap(&t, -5.0, any) > 0.0);
    assert_eq!(lap(&t, -8.0, any), 0.0);
}

/// A plane after a floor starts where it started without that floor, so a
/// ramp that was permitted stays permitted: the planes' cuts are the same.
#[test]
fn the_planes_are_entered_as_without_the_floor() {
    let up = floor_and_pad([-8.0; 4]);
    let on = floor_and_pad([-10.0 - 4e-7; 4]); // no level of its own
    for link in [Link::Clearance, Link::Retract, Link::KeepDown] {
        for entry in [Entry3D::Ramp, Entry3D::Helix] {
            let mut p = params(entry, PocketStrategy::Zigzag, 5.0, -20.0);
            p.links.level = link;
            let (a, b) = (pocket3d(&up, &rect(90.0, 40.0), &p).expect("plan"), pocket3d(&on, &rect(90.0, 40.0), &p).expect("plan"));
            assert!(lap(&a, -8.0, any) > 0.0);
            assert!(a.is_chained());
            let enter = |t: &Toolpath| t.moves.iter().position(|m| m.kind != MoveKind::Rapid && (m.to.z + 10.0).abs() < 1e-3).expect("Z-10");
            let (i, k) = (enter(&a), enter(&b));
            assert_eq!(a.moves[i], b.moves[k], "{link:?} {entry:?}");
            // A kept-down link goes on from the depth of the plane above:
            // back down there by a rapid, with its last bit fed.
            let h = p.links.approach.plunge_height + 1e-9;
            let back = |t: &Toolpath, from: f64, n: usize| {
                let left = t.moves[..n].iter().rposition(|m| m.kind == MoveKind::Feed && m.from.z == from && m.to.z == from).expect("a cut");
                t.moves[left..n].iter().filter(|m| m.kind == MoveKind::Plunge && m.to.z == -5.0 && m.from.z - m.to.z <= h).count()
            };
            assert_eq!(back(&a, -8.0, i), back(&b, -5.0, k) + usize::from(link == Link::KeepDown), "{link:?} {entry:?}");
        }
    }
}

/// A ledge 1.1 mm wide, its top at Z-8, beside a wall that stands to Z0. The
/// tool cannot stand on it, but its disc reaches all of it along the wall.
/// One of 0.9 mm (a sixth of the 6 mm tool is 1 mm) is left and named: the
/// stairs of a relief would take a lap for each.
#[test]
fn a_ledge_narrower_than_the_tool_radius_is_cut_along_the_wall() {
    let ledge = |wide: f64| {
        let mut f = pad([0.0, 0.0, 90.0, 40.0], -20.0, [-14.0; 4]);
        f.extend(pad([0.0, 0.0, 30.0, 40.0], -14.0, [0.0; 4]));
        f.extend(pad([30.0, 0.0, 30.0 + wide, 40.0], -14.0, [-8.0; 4]));
        f
    };
    let f = ledge(1.1);
    for s in [PocketStrategy::OffsetRings, PocketStrategy::Zigzag, PocketStrategy::Waterline] {
        let t = pocket3d(&f, &rect(90.0, 40.0), &params(Entry3D::Helix, s, 5.0, -14.0)).expect("plan");
        assert!(lap(&t, -8.0, |q| (q.x - 33.0).abs() < 1e-3) > 30.0, "{s:?}: the ledge keeps its stock");
        assert!(t.moves.iter().all(|m| m.to.z > -1e-9 || m.to.x > 33.0 - 1e-3), "{s:?}: into the wall");
        assert_eq!(lap(&t, -8.0, |q| q.x > 31.1 + R + 0.1), 0.0, "{s:?}: a lap away from the ledge");
        assert!(!t.notes.iter().any(|n| n.starts_with(LEDGES_LEFT)), "{s:?}: {:?}", t.notes);
        let t = pocket3d(&ledge(0.9), &rect(90.0, 40.0), &params(Entry3D::Helix, s, 5.0, -14.0)).expect("plan");
        assert_eq!(lap(&t, -8.0, any), 0.0, "{s:?}");
        assert!(t.notes.iter().any(|n| *n == format!("{LEDGES_LEFT}: Z-8 (up to 3 mm can stay)")), "{s:?}: {:?}", t.notes);
    }
}

/// A wedge that falls from Z0 at x 60 to Z-14 at x 74, along all of y.
fn wedge() -> Vec<Triangle> {
    let (a, b, c) = ((60.0, -14.0), (74.0, -14.0), (60.0, 0.0));
    let at = |q: (f64, f64), y: f64| Point3::new(q.0, y, q.1);
    let mut f = vec![Triangle::new(at(a, 0.0), at(b, 0.0), at(c, 0.0)), Triangle::new(at(a, 40.0), at(c, 40.0), at(b, 40.0))];
    for (s, e) in [(b, a), (c, b), (a, c)] {
        f.extend([Triangle::new(at(s, 0.0), at(e, 0.0), at(e, 40.0)), Triangle::new(at(s, 0.0), at(e, 40.0), at(s, 40.0))]);
    }
    f
}

/// Z-7.5 is a plane of the rest pass (half of 5 mm) and here also the top
/// of the pad, which the first pass cut on its band only. The rest pass
/// still cuts the stair on the slope at Z-7.5, as it does without the pad.
#[test]
fn a_rest_plane_at_a_floors_height_is_not_read_as_cut() {
    let p = params(Entry3D::Helix, PocketStrategy::OffsetRings, 5.0, -14.0);
    let run = |top: f64| {
        let mut f = floor_and_pad([top; 4]);
        f.extend(wedge());
        pocket3d_with_rest(&f, &rect(90.0, 40.0), &p).expect("plan").0
    };
    let by_the_slope = |q: Point3| q.x > 60.0;
    let (at_plane, beside) = (lap(&run(-7.5), -7.5, by_the_slope), lap(&run(-8.5), -7.5, by_the_slope));
    assert!(beside > 30.0, "the stair on the slope is rest stock: {beside}");
    assert!((at_plane - beside).abs() < 1.0, "{at_plane} of {beside} mm");
}

/// The rest stock on the slope reaches into the band of a pad at its foot.
/// The rest pass does not go along the whole slope at the pad's level.
#[test]
fn a_floors_level_stays_on_its_band_in_the_rest_pass() {
    let mut f = pad([0.0, 0.0, 90.0, 40.0], -20.0, [-14.0; 4]);
    f.extend(pad([72.0, 10.0, 82.0, 30.0], -14.0, [-7.8; 4]));
    f.extend(wedge());
    let p = params(Entry3D::Helix, PocketStrategy::OffsetRings, 5.0, -14.0);
    let t = pocket3d_with_rest(&f, &rect(90.0, 40.0), &p).expect("plan").0;
    assert!(lap(&t, -7.8, any) > 0.0 && lap(&t, -7.5, any) > 0.0);
    assert_eq!(lap(&t, -7.8, |q| q.y < 10.0 - R - 0.1 || q.y > 30.0 + R + 0.1), 0.0, "a lap along the slope");
}

/// The air beside the stock is not lapped for a floor, and a floor at the
/// stock's edge is cut also by a tool that cannot plunge.
#[test]
fn a_deep_floor_at_the_stock_edge_laps_no_air() {
    let stock = rect(90.0, 40.0);
    let mut p = params(Entry3D::Helix, PocketStrategy::OffsetRings, 5.0, -14.0);
    p.links.approach.center_cutting = false;
    let mut f = pad([0.0, 0.0, 90.0, 40.0], -20.0, [-14.0; 4]);
    f.extend(pad([0.0, 10.0, 20.0, 30.0], -14.0, [-8.0; 4]));
    for air in [2.0, 4.0] {
        for start in [PassStart::Auto, PassStart::Outside] {
            p.pass_start = start;
            let t = pocket3d_open_prev(&f, &stock.offset(air * R).unwrap(), Some(OpenStock::prism(&stock)), &p, None).expect("plan");
            assert!(lap(&t, -8.0, any) > 0.0, "{air} {start:?}: {:?}", t.notes);
            let off = |q: Point3| (-q.x).max(q.x - 20.0).max(10.0 - q.y).max(q.y - 30.0);
            assert_eq!(lap(&t, -8.0, |q| off(q) > R + 1e-3), 0.0, "{air} {start:?}: Z-8 laps the air");
        }
    }
}
