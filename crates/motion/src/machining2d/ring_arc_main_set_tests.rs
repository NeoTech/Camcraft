//! Pins of `ring_arc_main` (#9276) on pockets with blended turns: the
//! pocket of our own search where a corner turned on a smaller arc and
//! the next arc of the ring ran on past the wall, and the rule itself on
//! two families of random pockets, read by a second reading of its own.
//! Provenance: our own fixtures (xorshift, Marsaglia 2003).

use super::*;
use crate::cl::MoveKind;
use crate::geo2d::Loop;
use crate::machining2d::pocket::{PocketStrategy, pocket};
use crate::machining2d::pocket_avoid;

/// The job of seed 1853: a 6 mm tool, leave 0, blended turns.
const WALL: [(f64, f64); 35] = [
    (24.014717, 14.379466), (2.764128, 17.302848), (1.55061, 16.25212), (0.369719, 15.164851), (-0.777445, 14.042053),
    (-1.889813, 12.884774), (-2.966349, 11.69409), (-4.00605, 10.471111), (-5.007949, 9.216975), (-5.971113, 7.932851),
    (-6.894643, 6.619935), (-7.77768, 5.279448), (-8.619402, 3.912641), (-9.419024, 2.520786), (-10.175803, 1.105178),
    (-10.889032, -0.332863), (-11.558049, -1.791998), (-12.182229, -3.270868), (-12.760991, -4.768096), (-13.293797, -6.282288),
    (-13.78015, -7.812032), (-12.561154, -8.784108), (-11.307141, -9.710571), (-10.019816, -10.59016), (-8.700931, -11.421679),
    (-7.35228, -12.203998), (-5.975698, -12.936051), (-4.573056, -13.616844), (-3.146264, -14.245449), (-1.697261, -14.821012),
    (-0.228019, -15.34275), (1.259463, -15.809953), (2.763162, -16.221986), (4.281032, -16.578288), (5.811009, -16.878374),
];

/// The job `wf100404-0` of our own check: a pocket with an island.
const DIVE: [(f64, f64); 45] = [
    (5.173802, 0.0), (5.061749, 1.166721), (4.863251, 2.302907), (4.624783, 3.095227), (4.307428, 3.786111), (3.915897, 4.375338),
    (3.431201, 4.888412), (2.863627, 5.302108), (2.2473, 5.593499), (1.600133, 5.763985), (0.889799, 5.818025), (0.219897, 5.755262),
    (-0.471715, 5.582838), (-1.191451, 5.294876), (-1.893085, 4.920269), (-2.744411, 4.373858), (-3.737522, 3.648676), (-4.566626, 2.924102),
    (-5.09815, 2.3257), (-5.511741, 1.699909), (-5.800843, 1.060675), (-5.976449, 0.376726), (-6.022866, -0.296058), (-5.95598, -0.913795),
    (-5.78145, -1.523837), (-5.494604, -2.119604), (-5.117434, -2.65897), (-4.62359, -3.177691), (-4.008689, -3.666105), (-3.286817, -4.115189),
    (-2.447693, -4.548285), (-1.303673, -5.056078), (-0.224019, -5.423598), (0.551223, -5.580153), (1.328353, -5.622232), (2.027426, -5.545326),
    (2.718439, -5.342081), (3.305675, -5.044596), (3.814893, -4.66081), (4.270003, -4.169928), (4.625297, -3.62193), (4.892251, -3.018412),
    (5.085313, -2.311909), (5.184572, -1.573656), (5.207233, -0.786207),
];
const DIVE_ISLAND: [(f64, f64); 33] = [
    (0.397065, 0.0), (0.407799, 0.050234), (0.407057, 0.101096), (0.395569, 0.146558), (0.371335, 0.192213), (0.338654, 0.229019),
    (0.297836, 0.258747), (0.247855, 0.281827), (0.180872, 0.299163), (0.07741, 0.313718), (-0.075142, 0.344497), (-0.182374, 0.346771),
    (-0.240293, 0.331098), (-0.285158, 0.306381), (-0.321982, 0.272558), (-0.34998, 0.229966), (-0.367572, 0.179197), (-0.372977, 0.130817),
    (-0.36886, 0.078667), (-0.351515, 0.012707), (-0.312393, -0.08475), (-0.25378, -0.254608), (-0.204186, -0.33737), (-0.162284, -0.376905),
    (-0.117234, -0.402548), (-0.070213, -0.415956), (-0.022843, -0.417984), (0.028827, -0.407851), (0.07377, -0.388095), (0.115326, -0.359577),
    (0.161199, -0.314845), (0.223977, -0.23533), (0.364154, -0.06835),
];

struct Rng(u64);

impl Rng {
    fn unit(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    fn within(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.unit()
    }
    fn pick(&mut self, v: &[f64]) -> f64 {
        v[(self.unit() * v.len() as f64) as usize % v.len()]
    }
}

fn micro(v: f64) -> f64 {
    (v * 1e6).round() / 1e6
}

/// A round wall with two waves on it, meshed in `n` chords, with noise.
fn wavy_wall(g: &mut Rng) -> Vec<Point2> {
    let r = g.within(7.0, 20.0);
    let n = (std::f64::consts::TAU * r / g.within(0.35, 1.3)) as usize;
    let (k, a, k2, a2, f) = (2.0 + (g.unit() * 6.0).floor(), g.within(0.0, 0.08), 3.0 + (g.unit() * 9.0).floor(), g.within(0.0, 0.02), g.within(0.0, 6.0));
    let noise = g.pick(&[0.0, 1e-5, 2e-4, 5e-4, 1e-3, 2e-3, 3e-3]);
    let at = |i: usize| std::f64::consts::TAU * i as f64 / n as f64;
    (0..n).map(at).map(|t| (t, r * (1.0 + a * (k * t).cos() + a2 * (k2 * t + f).cos()) + noise * (g.unit() - 0.5) * 2.0)).map(|(t, q)| Point2::new(micro(q * t.cos()), micro(q * t.sin()))).collect()
}

/// A polygon with one sharp corner between two straight sides; most of
/// the other sides are hollow arcs, each meshed by itself.
fn hollow_wall(g: &mut Rng) -> Vec<Point2> {
    let (m, r) = (3 + (g.unit() * 5.0) as usize, g.within(7.0, 18.0));
    let f = g.within(0.0, 1.0);
    let mut turns: Vec<f64> = (0..m).map(|i| f + std::f64::consts::TAU * (i as f64 + g.within(-0.25, 0.25)) / m as f64).collect();
    turns.sort_by(f64::total_cmp);
    let mut corner = |(i, t): (usize, &f64)| {
        let q = r * if i == 0 { g.within(1.2, 1.9) } else { g.within(0.8, 1.1) };
        Point2::new(q * t.cos(), q * t.sin())
    };
    let c: Vec<Point2> = turns.iter().enumerate().map(&mut corner).collect();
    let noise = g.pick(&[0.0, 1e-5, 2e-4, 5e-4, 1e-3, 2e-3]);
    let mut pts = Vec::new();
    for i in 0..m {
        let (a, b) = (c[i], c[(i + 1) % m]);
        pts.push(a);
        if i == 0 || i + 1 == m || g.unit() < 0.15 {
            continue;
        }
        let l = (b.x - a.x).hypot(b.y - a.y);
        let rad = l * g.within(0.55, 2.5);
        let h = (rad * rad - 0.25 * l * l).sqrt() / l;
        let o = Point2::new(0.5 * (a.x + b.x) - (b.y - a.y) * h, 0.5 * (a.y + b.y) + (b.x - a.x) * h);
        let from = (a.y - o.y).atan2(a.x - o.x);
        let sweep = ((b.y - o.y).atan2(b.x - o.x) - from).rem_euclid(std::f64::consts::TAU);
        let sag = g.within(0.002, 0.0102);
        let k = ((sweep / (2.0 * (1.0 - sag / rad).acos())).ceil() as usize).max(2);
        for t in (1..k).map(|j| from + sweep * j as f64 / k as f64) {
            let q = rad + noise * (g.unit() - 0.5) * 2.0;
            pts.push(Point2::new(o.x + q * t.cos(), o.y + q * t.sin()));
        }
    }
    pts.iter().map(|p| Point2::new(micro(p.x), micro(p.y))).collect()
}

/// The pocket and the job of a seed.
pub(super) fn job(seed: u64) -> (Vec<Point2>, PocketParams) {
    let mut g = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    (0..5).for_each(|_| _ = g.unit());
    let wall = if seed.is_multiple_of(2) { wavy_wall(&mut g) } else { hollow_wall(&mut g) };
    let d = g.pick(&[1.0, 2.0, 3.0, 4.0, 6.0, 8.0]);
    let mut p = PocketParams { tool_diameter: d, bottom_z: -1.0, blend_turns: true, ..super::path::params(micro(d * g.within(0.2, 0.48))) };
    p.climb = g.unit() < 0.5;
    p.stock_to_leave = g.pick(&[0.0, 0.0, 0.0, 0.001, 0.005]);
    if g.unit() < 0.2 {
        p.strategy = PocketStrategy::Waterline;
    }
    (wall, p)
}

pub(super) fn region(wall: &[Point2]) -> Option<Region> {
    Loop::new(wall.to_vec()).and_then(|l| Region::new(vec![l])).ok()
}

/// The path that is posted: of a pocket, or of the same pocket with a
/// protected post in it (the keep-out emitter).
fn posted(area: &Region, p: &PocketParams, post: bool) -> Option<Toolpath> {
    if post { pocket_avoid(area, p, &super::path::post(p.tool_diameter)).ok() } else { pocket(area, p).ok() }
}

/// The path of the emitter by itself, with the fit of `main` or with
/// arcs put back to lines.
fn alone(area: &Region, p: &PocketParams, post: bool, main: bool) -> Option<Toolpath> {
    let _end = End;
    RUN.set(Run { on: true, main, ..Run::default() });
    posted(area, p, post)
}

/// How far `q` stands from the move, read on its circle.
fn dist(q: Point2, m: &Move) -> f64 {
    let (a, b) = (m.from, m.to);
    let Some(arc) = m.arc else {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let l2 = dx * dx + dy * dy;
        let t = if l2 > 0.0 { (((q.x - a.x) * dx + (q.y - a.y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
        return (q.x - a.x - dx * t).hypot(q.y - a.y - dy * t);
    };
    let c = arc.center;
    let (from, to) = if arc.ccw { (a, b) } else { (b, a) };
    let turn = |x: f64, y: f64| ((y - c.y).atan2(x - c.x) - (from.y - c.y).atan2(from.x - c.x)).rem_euclid(std::f64::consts::TAU);
    let off = |x: f64, y: f64| (x - c.x).hypot(y - c.y);
    if turn(q.x, q.y) <= turn(to.x, to.y) {
        (off(q.x, q.y) - off(a.x, a.y).max(off(b.x, b.y))).abs()
    } else {
        (q.x - a.x).hypot(q.y - a.y).min((q.x - b.x).hypot(q.y - b.y))
    }
}

/// The feeds of a path at the level.
fn feeds(t: &Toolpath) -> Vec<Move> {
    t.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.from.z == -1.0 && m.to.z == -1.0).copied().collect()
}

/// How much deeper `path` cuts than `main` at a point of the wall that it
/// is past, at the most, with the point; each 0.01 mm of the wall near a
/// move that `main` does not have.
fn deeper(wall: &[Point2], rad: f64, path: &Toolpath, main: &Toolpath) -> (f64, Point2) {
    let (path, main) = (feeds(path), feeds(main));
    let new: Vec<&Move> = path.iter().filter(|m| !main.contains(m)).collect();
    let mut worst = (f64::NEG_INFINITY, Point2::new(0.0, 0.0));
    for (i, u) in wall.iter().enumerate() {
        let w = wall[(i + 1) % wall.len()];
        let l = (w.x - u.x).hypot(w.y - u.y);
        let n = (l / 0.01).ceil().max(1.0);
        for q in (0..=n as usize).map(|j| j as f64 / n).map(|t| Point2::new(u.x + (w.x - u.x) * t, u.y + (w.y - u.y) * t)) {
            let past = |ms: &mut dyn Iterator<Item = &Move>| rad - ms.map(|m| dist(q, m)).fold(f64::INFINITY, f64::min);
            let at = past(&mut new.iter().copied());
            if at > 0.0 {
                let more = at - past(&mut main.iter()).max(0.0);
                if more > worst.0 {
                    worst = (more, q);
                }
            }
        }
    }
    worst
}

/// The rule by a second reading: `path` is `main` but for arcs of `main`
/// that are cut as lines and pieces. The points of these stand on the arc
/// (to the fit's tolerance, none past its circle), each one farther along
/// it than the one before, from its start to its end.
fn is_main_but_for_lines(path: &Toolpath, main: &Toolpath) -> bool {
    let mut rest = path.moves.iter().peekable();
    for m in &main.moves {
        let Some(first) = rest.next() else { return false };
        if first == m {
            continue;
        }
        let (Some(arc), true) = (m.arc, first.from == m.from) else { return false };
        let mut part = vec![*first];
        while part.last().is_some_and(|o| o.to != m.to) {
            let Some(o) = rest.next() else { return false };
            part.push(*o);
        }
        // The turn from the start of the arc to `q`, by the dot and the cross product.
        let ray = |q: Point3| (q.x - arc.center.x, q.y - arc.center.y);
        let turn = |q: Point3| {
            let (a, b) = (ray(m.from), ray(q));
            let left = (a.0 * b.1 - a.1 * b.0).atan2(a.0 * b.0 + a.1 * b.1);
            (if arc.ccw { left } else { -left }).rem_euclid(std::f64::consts::TAU)
        };
        let r = |q: Point3| ray(q).0.hypot(ray(q).1);
        let out = r(m.from).max(r(m.to)) + 1e-6;
        let on = |o: &Move| r(o.to) <= out && r(o.to) > out - 0.0101 && o.to.z == m.to.z && turn(o.from) < turn(o.to);
        let alike = |o: &Move| o.kind == m.kind && o.feed == m.feed && o.arc.is_none_or(|a| a == arc);
        if !part.iter().all(|o| on(o) && alike(o)) || !part.iter().any(|o| o.arc.is_none()) {
            return false;
        }
    }
    rest.next().is_none()
}

/// Reads a job: which path is posted (`true`: the one with lines), after
/// a check that it is `main` but for the lines, or `main`, and that it is
/// nowhere deeper than `main` at the wall. `None`: no arc went back.
fn read(name: &str, wall: &[Point2], p: &PocketParams, post: bool) -> Option<bool> {
    let area = region(wall)?;
    let (Some(ours), Some(main), Some(lines)) = (posted(&area, p, post), alone(&area, p, post, true), alone(&area, p, post, false)) else { panic!("{name}: no path") };
    if lines.moves == main.moves {
        assert!(ours.moves == main.moves, "{name}: nothing went back");
        return None;
    }
    let kept = is_main_but_for_lines(&lines, &main);
    assert!(ours == if kept { lines } else { main.clone() }, "{name}: the path with lines is main but for them: {kept}");
    let (more, at) = deeper(wall, 0.5 * p.tool_diameter, &ours, &main);
    assert!(more <= 1e-6, "{name}: {more} mm deeper than main at {at:?}");
    Some(kept)
}

// Seed 1853. The ring runs into a corner on an arc about (12.88, 24.19)
// and out of it on one about (36.49, -22.91). `main` turns the corner on
// 3 mm. The first arc goes back to lines but for its last piece, that
// piece is short, and the corner law turns on 0.75 mm. So both arcs run
// on farther into the corner than on `main`, and there the first bows
// 0.0038 mm past a wall that `main` clears by 0.04 mm. The two paths count
// the same corners.
#[test]
fn an_arc_does_not_run_on_past_the_wall_into_a_smaller_corner() {
    let wall: Vec<Point2> = WALL.iter().map(|q| Point2::new(q.0, q.1)).collect();
    let p = PocketParams { tool_diameter: 6.0, bottom_z: -1.0, blend_turns: true, climb: false, strategy: PocketStrategy::Waterline, ..super::path::params(2.057821) };
    let Some(area) = region(&wall) else { panic!("region") };
    let (Some(main), Some(lines)) = (alone(&area, &p, false, true), alone(&area, &p, false, false)) else { panic!("paths") };
    // The last arc about a centre: is it from `a` to `b`, and of radius `r`?
    let is = |t: &Toolpath, c: (f64, f64), r: f64, a: (f64, f64), b: (f64, f64)| {
        let near = |p: Point3, q: (f64, f64)| (p.x - q.0).hypot(p.y - q.1) < 1e-5;
        t.moves.iter().rfind(|m| m.arc.is_some_and(|k| k.center == Point2::new(c.0, c.1))).is_some_and(|m| near(m.from, a) && near(m.to, b) && ((m.from.x - c.0).hypot(m.from.y - c.1) - r).abs() < 1e-5)
    };
    let (before, after, end) = ((12.884072, 24.188918), (36.486822, -22.91137), (3.440628, 13.913752));
    let (a, b) = ((-8.299925, -8.127888), (-9.439889, -4.502738));
    assert!(is(&main, before, 38.641139, (-3.312893, -10.893784), a) && is(&main, (-6.655253, -5.618893), 3.0, a, b) && is(&main, after, 49.478688, b, end), "control: main");
    let (a, b) = ((-9.824602, -7.075339), (-10.089852, -6.215442));
    assert!(is(&lines, before, 38.641139, (-7.147768, -8.854433), a) && is(&lines, (-9.383841, -6.46852), 0.75, a, b) && is(&lines, after, 49.478688, b, end), "control: the path with lines");
    let (more, at) = deeper(&wall, 3.0, &lines, &main);
    assert!((more - 0.003793).abs() < 1e-5 && (at.x - -10.605714).hypot(at.y - -10.189834) < 1e-5, "control: {more} mm at {at:?}");
    let corners = |t: &Toolpath| t.notes.iter().filter(|n| n.starts_with("turn blends")).cloned().collect::<Vec<_>>();
    assert_eq!(corners(&lines), corners(&main), "control: the same corners are counted");
    assert_eq!(read("the job of seed 1853", &wall, &p, false), Some(false), "the path of main is posted");
}

// Job `wf100404-0` of our own check, no blended turns: the Arc entry does
// not fit, and the plunge that stands in for it goes down at a vertex of
// the walk. The walk with lines has other vertices, so it goes down at
// another place. The rule reads plunges and rapids as it reads feeds: the
// path of `main` is posted.
#[test]
fn a_plunge_at_another_place_is_the_path_of_main() {
    let ring = |w: &[(f64, f64)]| w.iter().map(|q| Point2::new(q.0, q.1)).collect::<Vec<_>>();
    let island = ring(&DIVE_ISLAND).into_iter().rev().collect();
    let Ok(area) = Loop::new(ring(&DIVE)).and_then(|w| Region::new(vec![w, Loop::new(island)?])) else { panic!("region") };
    let p = PocketParams { entry: crate::entry::Entry3D::Arc, strategy: PocketStrategy::Waterline, stock_to_leave: 0.001, stepdown: 0.748, bottom_z: -0.748, ..super::path::params(1.33) };
    let (Some(ours), Some(main), Some(lines)) = (posted(&area, &p, false), alone(&area, &p, false, true), alone(&area, &p, false, false)) else { panic!("paths") };
    // The moves of `t` that are no feeds and that `o` does not have.
    let own = |t: &Toolpath, o: &Toolpath| t.moves.iter().filter(|m| m.kind != MoveKind::Feed && !o.moves.contains(m)).map(|m| (m.kind, m.to.x, m.to.y)).collect::<Vec<_>>();
    let down = |x: f64, y: f64| vec![(MoveKind::Rapid, x, y), (MoveKind::Plunge, x, y)];
    assert_eq!((own(&main, &lines), own(&lines, &main)), (down(2.093986, 4.00568), down(1.540467, 4.227493)), "control: the two plunges");
    assert!(!is_main_but_for_lines(&lines, &main), "control: the second reading");
    assert_eq!(ours, main);
}

// The rule on random pockets: with the turns blended, not blended, and
// with a protected post in the pocket (the keep-out emitter). Each seed is
// posted with lines, or it is one of those that are named here, where
// another move changes too and the path of `main` is posted. That is
// another corner arc, and in 25430 a vertex that stands 1e-6 mm past the
// end of an arc: a line goes back along it, and the rule has no tolerance.
#[test]
fn a_random_pocket_is_main_but_for_lines_or_it_is_main() {
    let run = |seeds: &[u64], blend: bool, post: bool| -> (usize, Vec<u64>) {
        let read = |s: &u64| {
            let (wall, p) = job(*s);
            read(&format!("seed {s}, blend {blend}, post {post}"), &wall, &PocketParams { blend_turns: blend, ..p }, post).map(|kept| (*s, kept))
        };
        let (lines, main): (Vec<_>, Vec<_>) = seeds.iter().filter_map(read).partition(|(_, kept)| *kept);
        (lines.len(), main.iter().map(|(s, _)| *s).collect())
    };
    let named = [1040, 1853, 1863, 1926, 2448, 8459, 20591, 25430];
    let first: Vec<u64> = (1..=16).chain(named).collect();
    assert_eq!(run(&first, true, false), (10, named.to_vec()));
    assert_eq!(run(&first[..18], false, false), (12, vec![]));
    assert_eq!(run(&[1, 2, 3, 4, 5, 6, 20, 1853], true, true), (3, vec![20, 1853]));
}
