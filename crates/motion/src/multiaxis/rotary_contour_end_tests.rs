//! Pins of #10074: the ring one ball radius past a free end only touches
//! the end of the part, and the last digit of the mesh does not decide
//! where that ring, and so the path, starts.
//!
//! Provenance: our own fixtures (neutral bars: round, with a flat, square,
//! with a cone end), each with its exact shape in closed form. No vendor
//! material consulted.

use super::*;
use crate::cl::MoveKind;
use crate::det_trig::sin_cos;

/// Half the length of each bar. The bar of the issue is 120 mm long; only
/// the rings at its ends have a part in this, so these bars are short.
const HALF: f64 = 10.0;
/// The radius of the bar of the issue.
const R: f64 = 7.5;
/// Where the cone of the bar with a cone end starts.
const CONE: f64 = 4.0;
/// The distance of its flat from the axis.
const FLAT: f64 = 6.0;

/// The bar over the outline `at(j)` (Y, Z) of `n` points, from -[`HALF`] to
/// `end`, its ends fans from the axis (the far one from `HALF`: a cone).
fn prism(n: usize, end: f64, at: impl Fn(usize) -> (f64, f64)) -> Vec<Triangle> {
    let v = |j: usize, x: f64| {
        let (y, z) = at(j % n);
        Point3::new(x, y, z)
    };
    let mut f = Vec::new();
    for j in 0..n {
        let (a, b, c, d) = (v(j, -HALF), v(j + 1, -HALF), v(j, end), v(j + 1, end));
        f.extend([Triangle::new(a, b, d), Triangle::new(a, d, c)]);
        f.extend([Triangle::new(Point3::new(-HALF, 0.0, 0.0), b, a), Triangle::new(Point3::new(HALF, 0.0, 0.0), c, d)]);
    }
    f
}

fn on_circle(n: usize, r: f64) -> impl Fn(usize) -> (f64, f64) {
    move |j| {
        let (s, c) = sin_cos(TAU * j as f64 / n as f64);
        (r * c, r * s)
    }
}

/// The bar of the issue: a flat at `flat` from the axis, turned about X by
/// the angle of sine `s` and cosine `c`.
fn flat_bar(r: f64, flat: f64, (s, c): (f64, f64)) -> Vec<Triangle> {
    let round = on_circle(64, r);
    prism(64, HALF, move |j| {
        let (y, z) = round(j);
        let z = z.min(flat);
        (y * c - z * s, y * s + z * c)
    })
}

/// `x` moved by `k` last digits.
fn ulps(x: f64, k: i64) -> f64 {
    f64::from_bits(x.to_bits().checked_add_signed(k).expect("a neighbour"))
}

/// The bar of the issue, the sine and the cosine of its turn (120 degrees)
/// each changed by -1, 0 and +1 last digit: nine meshes.
fn nine(r: f64, flat: f64) -> impl Iterator<Item = ((i64, i64), Vec<Triangle>)> {
    let (s, c) = sin_cos(TAU / 3.0);
    (0..9).map(move |k| {
        let (ds, dc) = (k / 3 - 1, k % 3 - 1);
        ((ds, dc), flat_bar(r, flat, (ulps(s, ds), ulps(c, dc))))
    })
}

/// The job of the issue: the clearance 17.7 mm from the axis.
fn job(facets: &[Triangle], stock: Option<&[Triangle]>) -> Toolpath {
    let p = Finish3DParams { clearance_z: 17.7, ..params(0.1) };
    plan(facets, stock, &ball(), &p, &STILL, RadialHeights::NONE).expect("the bar plans")
}

/// The ball centre at the end of a move.
fn centre(to: Point3, axis: Option<[f64; 3]>) -> Point3 {
    let a = axis.expect("a posed move");
    Point3::new(to.x + BALL * a[0], to.y + BALL * a[1], to.z + BALL * a[2])
}

/// The distance from a point to an exact part.
type Off<'a> = &'a dyn Fn(Point3) -> f64;

/// How deep the ball goes into the exact part on the feed moves; `off` is the
/// distance from a point to that part.
fn depth(path: &Toolpath, off: impl Fn(Point3) -> f64) -> f64 {
    let mut deep = f64::NEG_INFINITY;
    for w in path.moves.windows(2).filter(|w| w[1].kind == MoveKind::Feed) {
        let (a, b) = (centre(w[0].to, w[0].axis), centre(w[1].to, w[1].axis));
        for i in 0..=8 {
            let t = f64::from(i) / 8.0;
            deep = deep.max(BALL - off(Point3::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t)));
        }
    }
    deep
}

/// The distance from (`y`, `z`) to the disc of radius [`R`] cut at `z` =
/// [`FLAT`].
fn off_cut_disc(y: f64, z: f64) -> f64 {
    let rho = y.hypot(z);
    if rho <= R && z <= FLAT {
        0.0
    } else if z * R <= FLAT * rho {
        rho - R
    } else {
        let half = (R * R - FLAT * FLAT).sqrt();
        (y.abs() - half).max(0.0).hypot(z - FLAT)
    }
}

/// The distance from (`x`, `rho`) to the bar of radius [`R`] with a cone
/// from [`CONE`] to its point at [`HALF`].
fn off_cone_bar(x: f64, rho: f64) -> f64 {
    if x >= -HALF && rho <= R && rho * (HALF - CONE) <= R * (HALF - x) {
        return 0.0;
    }
    let seg = |a: (f64, f64), b: (f64, f64)| {
        let (e, w) = ((b.0 - a.0, b.1 - a.1), (x - a.0, rho - a.1));
        let t = ((w.0 * e.0 + w.1 * e.1) / (e.0 * e.0 + e.1 * e.1)).clamp(0.0, 1.0);
        (w.0 - e.0 * t).hypot(w.1 - e.1 * t)
    };
    seg((-HALF, 0.0), (-HALF, R)).min(seg((-HALF, R), (CONE, R))).min(seg((CONE, R), (HALF, 0.0)))
}

/// How far `x` stands past the end of the bar.
fn past_end(x: f64) -> f64 {
    (x.abs() - HALF).max(0.0)
}

/// The rings of the path and how many of them are closed, by its note.
fn closed_of(path: &Toolpath) -> (usize, usize) {
    let note = path.notes.iter().find(|n| n.contains(" rings over axial stations ")).expect("a ladder note");
    let before = |mark: &str| {
        let head = note.split(mark).next().expect("a head");
        head.rsplit(' ').next().and_then(|n| n.parse().ok()).unwrap_or_else(|| panic!("a count before {mark}: {note}"))
    };
    (before(" rings over"), before(" closed ring(s)"))
}

/// The first pose stands where that of `want` does, and as many moves follow.
fn starts_like(tag: &str, got: &Toolpath, want: &Toolpath) {
    let first = |p: &Toolpath| (p.moves[0].to, p.moves[0].axis.expect("a posed move"));
    let ((to, a), (at, b)) = (first(got), first(want));
    let turn = (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt().to_degrees();
    assert!((to - at).dot(to - at).sqrt() < 1e-3 && turn < 1e-3, "{tag}: the path starts at {to:?} {a:?}, not at {at:?} {b:?}");
    assert_eq!(got.moves.len(), want.moves.len(), "{tag}: the count of moves");
}

#[test]
fn the_last_digit_of_the_mesh_does_not_move_the_start() {
    let paths: Vec<_> = nine(R, FLAT).map(|(k, m)| (k, job(&m, None))).collect();
    for (k, p) in &paths {
        starts_like(&format!("{k:?}"), p, &paths[4].1);
        let (rings, closed) = closed_of(p);
        assert_eq!(closed, rings, "{k:?}: each ring is whole, the ones past the two ends too");
    }
}

/// The X of each ring, in order.
fn stations(path: &Toolpath) -> Vec<f64> {
    let along = path.moves.windows(2).filter(|w| w[1].kind == MoveKind::Feed && (w[1].to.x - w[0].to.x).abs() < 1e-9);
    let mut at: Vec<f64> = along.map(|w| w[1].to.x).collect();
    at.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    at
}

/// A file in single precision moves each point by up to its last digit, so the
/// points of an end do not stand in one plane. Before, the ring past such an
/// end could be all air. No ring then held the next one at the stepover, and
/// each ring after it stood at a different X.
#[test]
fn the_points_of_an_end_out_of_one_plane_do_not_move_the_rings() {
    let digit = f64::from(HALF as f32 * f32::EPSILON);
    let plain = flat_bar(R, FLAT, sin_cos(TAU / 3.0));
    let want = stations(&job(&plain, None));
    let nudged = |seed: u64| {
        let nudge = move |x: f64, y: f64| {
            let k = ((x + 3.0 * y).to_bits().wrapping_mul(0x9e37_79b9_7f4a_7c15 ^ seed) >> 61) as f32 - 3.5;
            f64::from(x as f32 + k.signum() * f32::EPSILON * (x as f32).abs())
        };
        move |q: Point3| Point3::new(nudge(q.x, q.y + q.z), nudge(q.y, q.z), nudge(q.z, q.y))
    };
    // The middle of each end stands out by one last digit.
    let middle = |q: Point3| Point3::new(if q.y == 0.0 && q.z == 0.0 { q.x + digit.copysign(q.x) } else { q.x }, q.y, q.z);
    let moves: [(&str, &dyn Fn(Point3) -> Point3); 4] = [("middle", &middle), ("1", &nudged(1)), ("2", &nudged(2)), ("3", &nudged(3))];
    for (tag, at) in moves {
        let mesh: Vec<Triangle> = plain.iter().map(|t| Triangle::new(at(t.a), at(t.b), at(t.c))).collect();
        let path = job(&mesh, None);
        let (got, (rings, closed)) = (stations(&path), closed_of(&path));
        assert_eq!((rings, closed), (want.len(), want.len()), "{tag}: each ring is whole");
        assert!(got.len() == want.len() && got.iter().zip(&want).all(|(a, b)| (a - b).abs() < 1e-3), "{tag}: the rings stand at {got:.4?}, not at {want:.4?}");
        let to = path.moves[0].to;
        assert!((to - Point3::new(-HALF - BALL, -17.7, 0.0)).dot(to - Point3::new(-HALF - BALL, -17.7, 0.0)) < 1e-6, "{tag}: the path starts at {to:?}");
    }
}

/// Only a station within a micron of the last touch is read elsewhere.
#[test]
fn a_station_is_read_where_it_stands_but_for_the_last_micron() {
    let drop = RadialDrop::new(&flat_bar(R, FLAT, (0.0, 1.0)), &x_axis(), BALL).expect("a drop");
    let end = HALF + BALL;
    for s in [0.0, HALF, end - 0.002] {
        assert_eq!((drop.within_ends(s), drop.within_ends(-s)), (s, -s), "station {s}");
    }
    for s in [end, end + 1.0] {
        assert!((drop.within_ends(s) - (end - 0.001)).abs() < 1e-9 && (drop.within_ends(-s) + (end - 0.001)).abs() < 1e-9, "station {s}");
    }
}

/// Held ends: the rings stop at the planes of the ends, which are no last
/// touch. The digest is of the path before #10074.
#[test]
fn a_bar_with_two_held_ends_keeps_its_path() {
    let long = |q: Point3| Point3::new(q.x * 2.0, q.y, q.z);
    let stock: Vec<_> = prism(64, HALF, on_circle(64, R + 0.2)).iter().map(|t| Triangle::new(long(t.a), long(t.b), long(t.c))).collect();
    for (k, m) in nine(R, FLAT) {
        let path = job(&m, Some(&stock));
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for m in &path.moves {
            let a = m.axis.unwrap_or([0.0; 3]);
            for v in [m.to.x, m.to.y, m.to.z, a[0], a[1], a[2]] {
                h = (h ^ ((v * 1e6).round() as i64 as u64)).wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
        assert_eq!((path.moves.len(), h), (2715, 0x3795_909b_2134_2e31), "{k:?}: {h:#x}");
    }
}

/// The ring past a free end is whole now, and it stays out of the exact part.
#[test]
fn the_whole_end_ring_stays_out_of_the_exact_part() {
    let round = |c: Point3| (c.y.hypot(c.z) - R).max(0.0).hypot(past_end(c.x));
    let thin = |c: Point3| (c.y.hypot(c.z) - 2.95).max(0.0).hypot(past_end(c.x));
    let cone = |c: Point3| off_cone_bar(c.x, c.y.hypot(c.z));
    let flat = |c: Point3| off_cut_disc(c.y, c.z).hypot(past_end(c.x));
    // The corners of the flat are points of the mesh.
    let edge = (FLAT / R).acos();
    let arc = |j: usize| {
        let (s, c) = sin_cos(TAU / 4.0 + edge + (TAU - 2.0 * edge) * j as f64 / 255.0);
        (R * c, R * s)
    };
    let half = 5.0;
    let square = |c: Point3| (c.y.abs() - half).max(0.0).hypot((c.z.abs() - half).max(0.0)).hypot(past_end(c.x));
    let bars: [(&str, Vec<Triangle>, Off<'_>, usize); 5] = [
        ("round", prism(256, HALF, on_circle(256, R)), &round, 0),
        ("flat", prism(256, HALF, arc), &flat, 0),
        ("square", prism(4, HALF, |j| [(half, half), (-half, half), (-half, -half), (half, -half)][j]), &square, 0),
        // A little thinner than the ball: a ring there keeps the ball off the axis.
        ("thin", prism(256, HALF, on_circle(256, 2.95)), &thin, 0),
        ("cone", prism(256, CONE, on_circle(256, R)), &cone, 2),
    ];
    for (tag, mesh, off, open) in bars {
        let path = job(&mesh, None);
        let deep = depth(&path, off);
        assert!((-0.011..0.0).contains(&deep), "{tag}: {deep} mm into the exact part");
        let (rings, closed) = closed_of(&path);
        assert_eq!(rings - closed, open, "{tag}: the rings that are not whole (over the point of the cone)");
    }
}

/// The flat of this bar is nearer to the axis than the radius of the ball, so
/// the ring past an end has a gap over the flat (the round of radius 3 is cut).
/// The note of what is left there reads the depth of the stock off the edge of
/// the end, not off a line inside of it.
#[test]
fn the_depth_that_is_left_at_a_thin_end_is_read_off_its_edge() {
    let stock = prism(64, HALF, on_circle(64, 3.2));
    let path = job(&flat_bar(3.0, 2.4, (0.0, 1.0)), Some(&stock));
    let note = path.notes.iter().find(|n| n.contains("the rings stop where")).expect("a rest note");
    let deep = note.split("up to ").nth(1).and_then(|s| s.split(' ').next()).and_then(|n| n.parse::<f64>().ok()).expect("a depth");
    assert!((0.7..=0.81).contains(&deep), "0.8 mm of stock stands over the flat: {note}");
}
