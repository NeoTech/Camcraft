use super::StackClear;
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geometry::{Point3, Triangle, cube};
use crate::tools::ToolGeom;
use crate::verify::VerifyContext;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// A block 240 x 240 x 20 under Z0, turned 45 degrees about X: its top face
/// climbs along +Y, through the origin.
fn block() -> Vec<Triangle> {
    let c = std::f64::consts::FRAC_1_SQRT_2;
    let turn = |q: Point3| p(q.x, c * (q.y - q.z), c * (q.y + q.z));
    let b = cube(p(-120.0, -120.0, -20.0), p(120.0, 120.0, 0.0));
    b.facets.iter().map(|t| Triangle::new(turn(t.a), turn(t.b), turn(t.c))).collect()
}

/// A 10 mm ball: 22 of flute, 38 of shank, a holder 32 across and 50 long.
fn ball() -> ToolGeom {
    ToolGeom { radius: 5.0, nose_radius: 5.0, flute_len: 22.0, shank_radius: 5.0, shank_len: 38.0, holder_radius: 16.0, holder_len: 50.0 }
}

/// The tool leaning `deg` about X (minus: along the block's own normal).
fn axis(deg: f64) -> [f64; 3] {
    let (s, c) = deg.to_radians().sin_cos();
    [0.0, s, c]
}

/// One cut from the turned block's face middle, `x` long, that begins at
/// `from` degrees of lean and ends at `to`; the first move sets `from`.
fn cut(from: f64, to: f64, x: f64) -> Toolpath {
    let feed = |a: Point3, b: Point3, deg: f64| Move { axis: Some(axis(deg)), ..Move::new(MoveKind::Feed, a, b, None) };
    let tip = |deg: f64, x: f64| {
        // The ball rests on the face: its centre stands 5 mm off it.
        let (c, a) = (5.0 * std::f64::consts::FRAC_1_SQRT_2, axis(deg));
        p(x, -c - 5.0 * a[1], c - 5.0 * a[2])
    };
    Toolpath { moves: vec![feed(tip(from, 0.0), tip(from, 0.0), from), feed(tip(from, 0.0), tip(to, x), to)], ..Toolpath::default() }
}

fn clear(path: &Toolpath, solids: &[&[Triangle]], tool: &ToolGeom) -> bool {
    let cx = VerifyContext { tool, stack_solids: solids, ..VerifyContext::default() };
    let stack = StackClear::new(path, &cx);
    assert!(stack.leaning()[1] == stack.proves(1), "a leaning cut is asked first");
    stack.proves(1)
}

#[test]
fn a_lean_along_the_slope_s_own_normal_is_proved_clear() {
    let (b, t) = (block(), ball());
    assert!(clear(&cut(-45.0, -45.0, 4.0), &[&b], &t), "square to the face");
    assert!(clear(&cut(-30.0, -27.0, 4.0), &[&b], &t), "turning, 15 degrees off square");
    assert!(clear(&cut(-80.0, -20.0, 4.0), &[&b], &t), "a wide turn is halved until it is proved");
}

#[test]
fn a_shank_or_holder_in_the_solid_is_never_proved() {
    let (b, t) = (block(), ball());
    // Lying 5 degrees over the face, uphill: the holder is in the block's face.
    assert!(!clear(&cut(40.0, 40.0, 4.0), &[&b], &t));
    // Both ends clear, the holder through the face between them.
    assert!(!clear(&cut(-45.0, 40.0, 1.0), &[&b], &t));
    // A wall that only the holder's rim meets.
    let wall = cube(p(-20.0, -90.0, 40.0), p(20.0, -60.0, 60.0));
    assert!(!clear(&cut(-45.0, -45.0, 4.0), &[&b, &wall.facets], &t));
}

/// The whole stack inside a solid touches no facet: its end says so.
#[test]
fn a_stack_swallowed_whole_is_never_proved() {
    let big = cube(p(-500.0, -500.0, -500.0), p(500.0, 500.0, 500.0));
    assert!(!clear(&cut(-45.0, -45.0, 4.0), &[&big.facets], &ball()));
}

#[test]
fn every_doubt_proves_nothing() {
    let (b, t) = (block(), ball());
    let path = cut(-45.0, -45.0, 4.0);
    assert!(!clear(&path, &[], &t), "no solid");
    assert!(!clear(&path, &[&b[1..]], &t), "an open shell");
    let mut far = path.clone();
    far.moves[1].to.x = f64::NAN;
    assert!(!clear(&far, &[&b], &t), "no number");
}

/// An upright cut is not asked first, and proved when a law names it.
#[test]
fn an_upright_cut_is_proved_on_request() {
    let (b, t) = (block(), ball());
    let solids: [&[Triangle]; 1] = [&b];
    let cx = VerifyContext { tool: &t, stack_solids: &solids, ..VerifyContext::default() };
    let cut = |z: f64| Toolpath { moves: vec![Move::new(MoveKind::Feed, p(0.0, 0.0, z), p(4.0, 0.0, z), None)], ..Toolpath::default() };
    let (over, low) = (cut(2.0), cut(-30.0));
    assert_eq!((StackClear::new(&over, &cx).leaning()[0], StackClear::new(&over, &cx).proves(0)), (false, true));
    assert!(!StackClear::new(&low, &cx).proves(0), "the shank is in the block");
}

/// The proof against dense points of the stack itself: where it holds, no
/// point of shank or holder at any step of the move is in the block. The
/// other way it may only fail near a touch.
#[test]
fn no_proved_move_has_a_point_of_the_stack_in_the_block() {
    let (b, t) = (block(), ball());
    let solids: [&[Triangle]; 1] = [&b];
    let cx = VerifyContext { tool: &t, stack_solids: &solids, ..VerifyContext::default() };
    let c = std::f64::consts::FRAC_1_SQRT_2;
    // Turned back, the block is the box it was made as.
    let within = |q: Point3, by: f64| {
        let (y, z) = (c * (q.y + q.z), c * (q.z - q.y));
        q.x.abs() < 120.0 + by && y.abs() < 120.0 + by && z > -20.0 - by && z < by
    };
    let mut seed = 5u64;
    let mut roll = |lo: f64, hi: f64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        lo + (hi - lo) * ((seed >> 33) as f64 / (1u64 << 31) as f64)
    };
    let (mut proved, mut touched) = (0, 0);
    for _ in 0..1500 {
        let (from, to) = (roll(-80.0, 80.0), roll(-80.0, 80.0));
        let to = from + (to - from) * 0.1;
        let a = p(roll(-125.0, 125.0), roll(-90.0, 90.0), roll(-90.0, 110.0));
        let e = p(a.x + roll(-6.0, 6.0), a.y + roll(-6.0, 6.0), a.z + roll(-6.0, 6.0));
        let feed = |q: Point3, w: Point3, deg: f64| Move { axis: Some(axis(deg)), ..Move::new(MoveKind::Feed, q, w, None) };
        let path = Toolpath { moves: vec![feed(a, a, from), feed(a, e, to)], ..Toolpath::default() };
        // The points of both bands over 5 steps of the way and of the turn.
        let points = |by: f64| {
            (0..=4).any(|w| {
                (0..=4).any(|g| {
                    let (w, g) = (f64::from(w) / 4.0, f64::from(g) / 4.0);
                    let d = axis(from + (to - from) * g);
                    let tip = p(a.x + (e.x - a.x) * w, a.y + (e.y - a.y) * w, a.z + (e.z - a.z) * w);
                    [(22.0, 5.0, 38.0), (60.0, 16.0, 50.0)].iter().any(|&(above, r, len)| {
                        (0..=20).any(|s| {
                            (0..16).any(|k| {
                                let (s, (sk, ck)) = (above + len * f64::from(s) / 20.0, (f64::from(k) * std::f64::consts::FRAC_PI_8).sin_cos());
                                // Across the axis: X, and X turned a quarter about it.
                                within(p(tip.x + d[0] * s + r * ck, tip.y + d[1] * s + r * sk * d[2], tip.z + d[2] * s - r * sk * d[1]), by)
                            })
                        })
                    })
                })
            })
        };
        if StackClear::new(&path, &cx).proves(1) {
            proved += 1;
            assert!(!points(0.0), "proved, yet in the block: {:?}", path.moves[1]);
        } else {
            touched += usize::from(points(1.0));
        }
    }
    assert!(proved > 300 && touched > 300, "both kinds are met: {proved} proved, {touched} touch");
}
