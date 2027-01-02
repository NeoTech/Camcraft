//! Pins of the flute's read against the facets (#8165): each gap that the
//! rays of the field leave, past the budget and inside it, and random poses
//! and moves against an own reckoning that shares no code with the law: dense
//! points of the part's skin and their plain distance inside the tool.
//! Our own fixtures: bars, slots and steps; no vendor material.

use super::*;

type P = [f64; 3];
type Outline = Vec<(f64, f64)>;

const B: f64 = 0.05;

fn tool(r: f64, cr: f64, flute: f64) -> Cutter {
    Cutter { radius: r, corner_r: cr, flute_len: flute, shank_radius: r, holder_radius: r, ..cutter() }
}

fn pt(q: P) -> Point3 {
    Point3::new(q[0], q[1], q[2])
}

/// One feed with the tool axis `a` all the way, read by the whole law.
fn run(part: &[Triangle], t: &Cutter, [from, to]: [P; 2], a: P, b: f64) -> bool {
    let w = both(&RotaryTurns::Letters, &path(vec![feed(pt(from), pt(to), a)]), &X_AXIS, (None, part), t, b);
    assert!(w.iter().all(|w| *w == Warning::Gouge { at: 0 }), "{w:?}");
    !w.is_empty()
}

/// Two feeds, a stand at the first pose and the move to the second, read by
/// the facets alone.
fn by_facets(part: &[Triangle], t: &Cutter, [from, to]: [P; 2], [a0, a1]: [P; 2], b: f64) -> bool {
    let solid = Part::build(&X_AXIS, None, part, 0.25).expect("a part");
    let (skin, pieces, closed) = (Skin::build(part), solid.pieces(part), |q: V3| solid.closed(q));
    let target = solid.target(&skin, pieces.as_ref(), &closed);
    let moves = [feed(pt(from), pt(from), a0), feed(pt(from), pt(to), a1)];
    let turns = RotaryTurns::LoneA;
    let mut track = Track::new(&turns, moves.first());
    track.step(&moves[0]);
    let way = track.step(&moves[1]).first;
    target.strikes(&rotary_body::read(t, b), (t.flute_len, t.radius, b), &Cut { from, to, way: &way })
}

/// A closed bar on X with the outline `o`.
fn prism(o: &[(f64, f64)], x0: f64, x1: f64) -> Vec<Triangle> {
    let at = |x: f64, (y, z): (f64, f64)| Point3::new(x, y, z);
    let mut f = Vec::new();
    for (&p, &q) in o.iter().zip(o.iter().cycle().skip(1)) {
        f.push(Triangle::new(at(x0, p), at(x0, q), at(x1, q)));
        f.push(Triangle::new(at(x0, p), at(x1, q), at(x1, p)));
    }
    for [p, q, r] in ears(o) {
        f.extend([x0, x1].map(|x| Triangle::new(at(x, p), at(x, q), at(x, r))));
    }
    f
}

/// The outline cut into triangles, an ear at a time.
fn ears(o: &[(f64, f64)]) -> Vec<[(f64, f64); 3]> {
    let turn = |a: (f64, f64), b: (f64, f64), c: (f64, f64)| (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
    let area: f64 = o.iter().zip(o.iter().cycle().skip(1)).map(|(p, q)| p.0 * q.1 - p.1 * q.0).sum();
    let mut left = o.to_vec();
    if area < 0.0 {
        left.reverse();
    }
    let mut cut = Vec::new();
    while left.len() > 3 {
        let n = left.len();
        let at = |i: usize| [left[(i + n - 1) % n], left[i], left[(i + 1) % n]];
        let ear = |i: &usize| {
            let [a, b, c] = at(*i);
            let inside = |&q: &(f64, f64)| ![a, b, c].contains(&q) && [turn(a, b, q), turn(b, c, q), turn(c, a, q)].iter().all(|t| *t >= -1e-10);
            turn(a, b, c) > 1e-10 && !left.iter().any(inside)
        };
        let i = (0..n).find(ear).expect("an ear");
        cut.push(at(i));
        left.remove(i);
    }
    cut.push([left[0], left[1], left[2]]);
    cut
}

fn around(o: &[(f64, f64)], deg: f64) -> Outline {
    let (s, c) = deg.to_radians().sin_cos();
    o.iter().map(|&(y, z)| (c * y - s * z, s * y + c * z)).collect()
}

fn flats(h: f64) -> Outline {
    vec![(h, h), (-h, h), (-h, -h), (h, -h)]
}

/// A round bar with a keyway from -w to w down to `floor`.
fn keyway(r: f64, w: f64, floor: f64) -> Outline {
    let a = (w / r).asin();
    let mut o: Outline = (0..=96).map(|k| (a + (std::f64::consts::TAU - 2.0 * a) * f64::from(k) / 96.0).sin_cos()).map(|(s, c)| (r * s, r * c)).collect();
    o.extend([(-w, floor), (w, floor)]);
    o
}

/// Points of the skin: each facet is halved across its longest edge until no
/// edge is longer than `step`, and the corners of the pieces are taken.
fn points(part: &[Triangle], step: f64) -> Vec<P> {
    let q = |p: Point3| [p.x, p.y, p.z];
    let mut left: Vec<[P; 3]> = part.iter().map(|t| [q(t.a), q(t.b), q(t.c)]).collect();
    let mut out: Vec<P> = left.iter().flatten().copied().collect();
    while let Some(t) = left.pop() {
        let len = |i: usize| (0..3).map(|k| (t[i][k] - t[(i + 1) % 3][k]).powi(2)).sum::<f64>().sqrt();
        let i = (0..3).max_by(|i, j| len(*i).total_cmp(&len(*j))).unwrap_or(0);
        if len(i) > step {
            let (a, b, c) = (t[i], t[(i + 1) % 3], t[(i + 2) % 3]);
            let m = [0, 1, 2].map(|k| 0.5 * (a[k] + b[k]));
            out.push(m);
            left.extend([[a, m, c], [m, b, c]]);
        }
    }
    out
}

/// How deep a point stands in a ball, bull nose or flat that has no top
/// (less than 0 outside it), and its height over the tip.
fn inside(p: &P, t: &Cutter, tip: P, a: P) -> (f64, f64) {
    let (r, cr) = (t.radius, t.corner_r);
    let w = [p[0] - tip[0], p[1] - tip[1], p[2] - tip[2]];
    let z = w[0] * a[0] + w[1] * a[1] + w[2] * a[2];
    let rho = (w[0] * w[0] + w[1] * w[1] + w[2] * w[2] - z * z).max(0.0).sqrt();
    (if z < cr && rho > r - cr { cr - (rho - r + cr).hypot(cr - z) } else { (r - rho).min(z) }, z)
}

/// How deep the skin stands in the flute.
fn deep(skin: &[P], t: &Cutter, tip: P, a: P) -> f64 {
    skin.iter().map(|p| inside(p, t, tip, a)).filter(|(_, z)| *z <= t.flute_len).fold(0.0, |b, (d, _)| b.max(d))
}

const PAST: [f64; 6] = [0.01, 0.05, 0.1, 0.15, 0.2, 0.3];

#[test]
fn a_flute_past_its_budget_in_a_shoulder_wall_is_held_at_every_station() {
    let held = |b: f64, past: f64| {
        (0..100)
            .filter(|i| {
                let w = 0.0025 * f64::from(*i);
                let x = w + 3.0 - b - past;
                run(&shoulder(w), &long_flute(), [[x, -1.0, 4.0], [x, 1.0, 4.0]], [0.0, 0.0, 1.0], b)
            })
            .count()
    };
    for past in [0.01, 0.05, 0.2] {
        assert_eq!(held(B, past), 100, "{past} mm past a budget of {B}");
    }
    assert_eq!((held(0.01, 0.01), held(0.1, 0.01)), (100, 100), "0.01 mm past a smaller and a larger budget");
    // A hair inside: at the budget to the last bit a ray says either.
    assert_eq!((held(0.01, -1e-5), held(B, -1e-5), held(0.1, -1e-5), held(B, -0.005)), (0, 0, 0, 0), "at the budget and inside it");
}

#[test]
fn a_flute_past_its_budget_in_a_wall_along_the_axis_is_held_at_every_phase() {
    // A slot in a 15 mm square bar, a 3 mm ball upright in it with its flute
    // in the wall that holds the axis, all of it turned through 50 phases.
    let o = [(-7.5, -7.5), (7.5, -7.5), (7.5, 7.5), (0.0, 7.5), (0.0, 4.5), (-5.0, 4.5), (-5.0, 7.5), (-7.5, 7.5)];
    let held = |past: f64| {
        (0..50)
            .filter(|i| {
                let deg = f64::from(*i) * 0.04;
                let (s, c) = deg.to_radians().sin_cos();
                let y = -1.5 + B + past;
                let tip = |x: f64| [x, c * y - s * 4.6, s * y + c * 4.6];
                run(&prism(&around(&o, deg), -4.0, 4.0), &tool(1.5, 1.5, 10.0), [tip(-1.0), tip(1.0)], [0.0, -s, c], B)
            })
            .count()
    };
    for past in PAST {
        assert_eq!(held(past), 50, "{past} mm past the budget");
    }
    for past in [-1e-5, -0.005] {
        assert_eq!(held(past), 0, "{past} mm past the budget");
    }
}

#[test]
fn a_thin_flute_deep_in_a_flat_is_held_between_the_rays() {
    // Two thicker than the budget of 0.1 mm, one thinner.
    let part = prism(&flats(6.0), -4.0, 4.0);
    for r in [0.2, 0.15, 0.05] {
        let held = |deep: f64| {
            (0..50)
                .filter(|i| {
                    let x = -2.0 + 0.005 * f64::from(*i);
                    run(&part, &tool(r, r, 10.0), [[x, 0.0, 6.0 - deep], [x + 2.0, 0.0, 6.0 - deep]], [0.0, 0.0, 1.0], 0.1)
                })
                .count()
        };
        assert_eq!((held(1.0), held(3.0), held(0.05)), (50, 50, 0), "radius {r}");
    }
}

#[test]
fn the_corner_of_a_bull_nose_and_the_flank_of_a_cone_are_read() {
    let part = prism(&flats(6.0), -6.0, 6.0);
    for lean in [10.0f64, 30.0, 60.0] {
        let (s, c) = lean.to_radians().sin_cos();
        for cr in [0.5, 1.0, 2.0] {
            // The corner's lowest point `d` under the flat, on a leaning pass.
            let at = |x: f64, d: f64| [x, 0.0, 6.0 - d + cr + (3.0 - cr) * s - cr * c];
            let held = |d: f64| run(&part, &tool(3.0, cr, 10.0), [at(-1.0, d), at(1.0, d)], [s, 0.0, c], B);
            assert!(held(B + 0.01), "corner {cr}, lean {lean}: 0.01 mm past the budget");
            assert!(![-0.01, 0.0, B - 0.005, B].map(held).contains(&true), "corner {cr}, lean {lean}: in contact or inside the budget");
        }
    }
    // A point of 90 degrees down in the flat, `d` deep across its flank.
    let cone = Cutter { tip_angle: 90.0, ..tool(3.0, 0.0, 10.0) };
    let held = |d: f64| {
        let z = 6.0 - d * 2f64.sqrt();
        run(&part, &cone, [[-1.0, 0.0, z], [1.0, 0.0, z]], [0.0, 0.0, 1.0], B)
    };
    assert!(held(B + 0.01) && !held(B) && !held(B - 0.005) && !held(0.0), "the cone by its depth across the flank");
}

#[test]
fn the_edge_of_a_slot_at_the_end_face_is_held() {
    // The pose of the issue: the tool upright beside the end of a bar whose
    // keyway stands 7.274 degrees round, 0.1955 mm deep in the slot's edge.
    let (s, c) = 7.274f64.to_radians().sin_cos();
    let (part, t) = (prism(&keyway(6.5, 1.7, 3.074), -4.0, 4.0), tool(1.5, 1.5, 25.0));
    for side in [1.0, -1.0] {
        let tip = [4.951, side * 2.768 * s, 2.768 * c];
        let axis = [0.0, side * s, c];
        let own = deep(&points(&part, 0.02), &t, tip, axis);
        assert!((own - 0.1955).abs() < 0.002, "the own reckoning: {own}");
        for b in [0.02, B, 0.1, 0.19] {
            assert!(run(&part, &t, [tip, tip], axis, b), "side {side}, budget {b}");
        }
        assert!(!run(&part, &t, [tip, tip], axis, 0.2), "side {side}: inside a budget of 0.2 mm");
    }
    // The bar without the slot, the ball as near to its end.
    let round = prism(&keyway(6.5, 0.01, 6.49), -4.0, 4.0);
    let tip = [5.49, 0.0, 2.768];
    assert!(!run(&round, &t, [tip, tip], [0.0, 0.0, 1.0], 0.1), "no slot: silent");
}

#[test]
fn a_flute_all_in_the_part_meets_no_facet_and_is_held() {
    let part = prism(&flats(20.0), -20.0, 20.0);
    let t = tool(1.0, 1.0, 3.0);
    let up = [[0.0, 0.0, 1.0]; 2];
    assert!(by_facets(&part, &t, [[-1.0, 0.0, 8.0], [1.0, 0.0, 8.0]], up, B), "deep in the bar");
    assert!(!by_facets(&part, &t, [[-1.0, 0.0, 21.0], [1.0, 0.0, 21.0]], up, B), "over it");
    assert!(!by_facets(&part, &t, [[23.0, 0.0, 8.0], [25.0, 0.0, 8.0]], up, B), "past its end");
}

#[test]
fn a_cut_between_two_samples_is_held() {
    // A 0.6 mm ball across the edge of a bar that stands on its corner: 0.01
    // mm past the budget it is in the edge for 0.15 mm of its way, and the
    // rays are read each 0.25 mm.
    let h = 6.0;
    let part = prism(&around(&flats(h), 45.0), -4.0, 4.0);
    let z = h * 2f64.sqrt();
    for i in 0..25 {
        let y = -3.0 + 0.01 * f64::from(i);
        let held = |d: f64| run(&part, &tool(0.3, 0.3, 10.0), [[0.1, y, z - d], [0.1, y + 6.0, z - d]], [0.0, 0.0, 1.0], B);
        assert!(held(B + 0.01), "from Y {y}: past the budget");
        assert!(!held(B - 0.001), "from Y {y}: inside it");
    }
}

#[test]
fn an_open_station_is_not_judged_and_the_next_one_is() {
    // Two bars end to end, one facet of the first one's top flat missing.
    let mut part = prism(&flats(6.0), -8.0, 0.0);
    let top = |t: &Triangle| [t.a, t.b, t.c].iter().all(|q| q.z == 6.0);
    let hole = part.iter().position(top).expect("a top facet");
    part.remove(hole);
    part.extend(prism(&flats(6.0), 0.0, 8.0));
    let held = |x: f64| {
        let ends = [[x, -4.0, 5.8], [x + 1.0, -4.0, 5.8]];
        let up = [0.0, 0.0, 1.0];
        (by_facets(&part, &tool(1.0, 1.0, 10.0), ends, [up; 2], B), run(&part, &tool(1.0, 1.0, 10.0), ends, up, B))
    };
    assert_eq!(held(3.0), (true, true), "closed stations");
    assert_eq!(held(-5.0), (false, false), "open stations");
}

#[test]
fn a_flute_of_another_shape_is_not_judged_and_never_passed() {
    let p = path(vec![feed(Point3::new(-1.0, 0.0, 20.0), Point3::new(1.0, 0.0, 20.0), [0.0, 0.0, 1.0])]);
    let piloted = Cutter { pilot: Some((1.0, 2.0)), ..tool(3.0, 0.0, 10.0) };
    let w = both(&RotaryTurns::Letters, &p, &X_AXIS, (None, &prism(&flats(6.0), -4.0, 4.0)), &piloted, B);
    assert_eq!(w, vec![Warning::EnvelopeUnjudged { at: 0, why: EnvelopeUnjudgedWhy::Unjudgeable }]);
    assert!(w.iter().all(Warning::blocks_post));
}

/// Our own generator: the numbers are the same on every host.
struct Dice(u64);

impl Dice {
    fn f(&mut self, lo: f64, hi: f64) -> f64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        lo + (hi - lo) * ((self.0 >> 11) as f64 / (1u64 << 53) as f64)
    }
}

/// Random moves of a tool near the skin of four bars, half of them with no
/// travel at all: how many are held, and the two kinds of fault - held with
/// the flute nowhere near past its budget, and passed with a pose more than
/// 0.005 mm past it.
fn random_moves(seed: u64, n: usize, step: f64) -> (usize, usize, Vec<String>) {
    let mut g = Dice(seed);
    let parts = [
        prism(&around(&flats(3.0), g.f(0.0, 90.0)), -2.0, 2.0),
        prism(&around(&keyway(4.0, 1.2, 2.0), g.f(0.0, 360.0)), -2.0, 2.0),
        prism(&around(&keyway(3.5, 0.6, 1.5), g.f(0.0, 360.0)), -1.0, 1.0),
        prism(&around(&[(3.0, -3.0), (3.0, 1.0), (1.0, 1.2), (0.8, 3.5), (-3.0, 3.0), (-2.0, -3.0)], g.f(0.0, 360.0)), -1.5, 1.5),
    ];
    let (skins, rough) = (parts.each_ref().map(|p| points(p, step)), parts.each_ref().map(|p| points(p, 0.12)));
    let (mut held, mut clear, mut wrong) = (0, 0, Vec::new());
    for i in 0..n {
        let (part, skin) = (&parts[i % 4], &skins[i % 4]);
        let r = g.f(0.2, 1.5);
        let cr = [r, 0.0, r * g.f(0.1, 0.9)][i % 3];
        let b = [0.01, B, 0.1][i / 3 % 3];
        let t = tool(r, cr, 9.0);
        let (x, side, th) = (g.f(-2.5, 2.5), g.f(-1.5, 1.5), g.f(-180.0, 180.0));
        let axis = |deg: f64| [0.0, -deg.to_radians().sin(), deg.to_radians().cos()];
        let at = |deg: f64, x: f64, h: f64| {
            let a = axis(deg);
            [x, a[2] * side + a[1] * h, -a[1] * side + a[2] * h]
        };
        // Down from the air to about the budget, by the own reckoning.
        let goal = b + g.f(-0.05, 0.1);
        let (mut lo, mut hi) = (-0.5, 8.0);
        for _ in 0..12 {
            let m = 0.5 * (lo + hi);
            if deep(&rough[i % 4], &t, at(th, x, m), axis(th)) > goal { lo = m } else { hi = m }
        }
        let (to, dx, dh) = if i % 2 == 0 { (th, 0.0, 0.0) } else { (th + g.f(-12.0, 12.0), g.f(-1.0, 1.0), g.f(-0.1, 0.1)) };
        let ends = [at(th, x, lo), at(to, x + dx, lo + dh)];
        let poses = if i % 2 == 0 { 0 } else { 60 };
        let pose = |s: f64| ([0, 1, 2].map(|j| ends[0][j] + s * (ends[1][j] - ends[0][j])), axis(th + s * (to - th)));
        // No depth changes by more than `far` from the middle of the move to
        // a pose of it, so a point that is twice that behind the deepest one
        // there is never the deepest.
        let gone: f64 = (0..3).map(|j| (ends[1][j] - ends[0][j]).powi(2)).sum::<f64>().sqrt();
        let far = 0.5 * gone + 0.5 * (to - th).abs().to_radians() * 12.0;
        let (tip, a) = pose(0.5);
        let most = skin.iter().map(|p| inside(p, &t, tip, a)).filter(|(_, z)| *z <= t.flute_len - far).fold(-99.0, |b: f64, (d, _)| b.max(d));
        let close: Vec<P> = skin.iter().filter(|p| inside(p, &t, tip, a).0 >= most - 2.0 * far).copied().collect();
        let own = (0..=poses)
            .map(|k| {
                let (tip, a) = pose(f64::from(k) / f64::from(poses.max(1)));
                deep(&close, &t, tip, a)
            })
            .fold(0.0, f64::max);
        let hit = by_facets(part, &t, ends, [axis(th), axis(to)], b);
        if hit { held += 1 } else { clear += 1 }
        // The points miss up to about half their step of a depth; the law
        // may leave 0.005 mm.
        if (hit && own < b - 0.6 * step) || (!hit && own > b + 0.0051) {
            wrong.push(format!("move {i}: held {hit}, own reckoning {own:.4}, budget {b}"));
        }
    }
    (held, clear, wrong)
}

#[test]
fn random_moves_are_held_by_their_depth_and_by_nothing_else() {
    let (held, clear, wrong) = random_moves(81_650, 80, 0.06);
    assert!(held > 20 && clear > 15, "both sides of the budget: {held} held, {clear} clear");
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
#[ignore = "heavy lane: 20,000 random moves against the own reckoning"]
fn twenty_thousand_random_moves_are_held_by_their_depth() {
    let runs: Vec<_> = std::thread::scope(|s| {
        let all: Vec<_> = (0..8u64).map(|k| s.spawn(move || random_moves(1_000 + 7 * k, 2_500, 0.04))).collect();
        all.into_iter().map(|h| h.join().expect("a run")).collect()
    });
    let count = runs.iter().fold((0, 0), |a, r| (a.0 + r.0, a.1 + r.1));
    println!("held {}, clear {}", count.0, count.1);
    let wrong: Vec<&String> = runs.iter().flat_map(|r| &r.2).collect();
    assert!(wrong.is_empty(), "{} of 20,000: {:#?}", wrong.len(), &wrong[..wrong.len().min(20)]);
}

#[path = "rotary_witness_tests.rs"]
mod witness;
