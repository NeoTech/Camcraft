//! The holder tilt's laws on a made-up wall: an upright path the holder
//! never meets comes back as it went in; beside a wall the tool leans
//! the least that clears, about the ball's centre; a lean turns off a
//! wall the ball is touching; the lean eases at the rate; and a wall
//! no lean inside the cap clears refuses by name.

use crate::cl::{Move, MoveKind, Toolpath};
use crate::geometry::{Point3, Triangle};

use super::super::avoid::{flute_hits_at, shank_hits_at, Shank};
use super::super::stamp::Station;
use super::{judged, pose_of, pose_run, upright_tilt, upright_touch, RATE};

const R: f64 = 5.98;
const INSET: f64 = 0.02;
const TOOL: Shank = Shank { flute_len: 9.0, shank_r: 6.0, shank_len: 36.0, holder_r: 22.0, holder_len: 35.0 };

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn rect(a: Point3, b: Point3, c: Point3, d: Point3) -> [Triangle; 2] {
    [Triangle::new(a, b, c), Triangle::new(a, c, d)]
}

/// The floor the ball rests on (z = 0) and a wall standing at `wall_y`,
/// facing the cut, tall enough to meet the holder.
fn floor_and_wall(wall_y: f64) -> Vec<Triangle> {
    let mut f = rect(p(-100.0, -60.0, 0.0), p(100.0, -60.0, 0.0), p(100.0, wall_y, 0.0), p(-100.0, wall_y, 0.0)).to_vec();
    f.extend(rect(p(-100.0, wall_y, 0.0), p(100.0, wall_y, 0.0), p(100.0, wall_y, 150.0), p(-100.0, wall_y, 150.0)));
    f
}

/// A path of tips: a rapid in, the moves through `pts`, a rapid out.
fn path(pts: &[Point3]) -> Toolpath {
    let above = |q: Point3| p(q.x, q.y, 30.0);
    let mut m = vec![Move::new(MoveKind::Rapid, above(pts[0]), pts[0], None)];
    m.extend(pts.windows(2).map(|w| Move::new(MoveKind::Feed, w[0], w[1], Some(1000.0))));
    m.push(Move::new(MoveKind::Rapid, pts[pts.len() - 1], above(pts[pts.len() - 1]), None));
    Toolpath::new(m)
}

fn clear(c: Point3, a: [f64; 3], facets: &[Triangle]) -> bool {
    let boxes: Vec<[f64; 6]> = facets
        .iter()
        .map(|f| {
            [
                f.a.x.min(f.b.x.min(f.c.x)),
                f.a.y.min(f.b.y.min(f.c.y)),
                f.a.z.min(f.b.z.min(f.c.z)),
                f.a.x.max(f.b.x.max(f.c.x)),
                f.a.y.max(f.b.y.max(f.c.y)),
                f.a.z.max(f.b.z.max(f.c.z)),
            ]
        })
        .collect();
    let fat = judged(&TOOL, R, INSET);
    !shank_hits_at(c, a, R, &fat, facets, &boxes) && !flute_hits_at(c, a, R, TOOL.flute_len, INSET, facets, &boxes)
}

/// The ball centre a posed move ends on: its tip plus `r` along its pose.
fn centre(m: &Move) -> Point3 {
    let a = m.axis.unwrap_or([0.0, 0.0, 1.0]);
    p(m.to.x + R * a[0], m.to.y + R * a[1], m.to.z + R * a[2])
}

fn lean_deg(a: [f64; 3]) -> f64 {
    a[2].clamp(-1.0, 1.0).acos().to_degrees()
}

#[test]
fn an_upright_path_the_holder_never_meets_comes_back_as_it_went_in() {
    let base = path(&[p(-20.0, -20.0, 0.0), p(20.0, -20.0, 0.0)]);
    let out = upright_tilt(&base, &floor_and_wall(30.0), R, &TOOL, 30.0, INSET).unwrap();
    assert_eq!(out, base);
}

#[test]
fn beside_a_wall_the_tool_leans_the_least_that_clears_about_the_ball_centre() {
    let facets = floor_and_wall(30.0);
    let out = upright_tilt(&path(&[p(-20.0, 15.0, 0.0), p(20.0, 15.0, 0.0)]), &facets, R, &TOOL, 30.0, INSET).unwrap();
    let cuts: Vec<&Move> = out.moves.iter().filter(|m| m.kind != MoveKind::Rapid && m.to.z < 1.0).collect();
    assert!(cuts.len() >= 40, "the cut is posed station by station: {}", cuts.len());
    for m in cuts {
        let a = m.axis.expect("a leaned path states every pose");
        let c = centre(m);
        assert!((c.y - 15.0).abs() < 1e-9 && (c.z - R).abs() < 1e-9, "the ball keeps the plan's centre: {c:?}");
        assert!(a[0].abs() < 1e-9 && a[1] < 0.0, "it leans straight away from the wall: {a:?}");
        let t = lean_deg(a);
        assert!(clear(c, a, &facets), "the pose clears at {t:.2} deg");
        assert!(!clear(c, pose_of(t - 0.5, -90f64.to_radians()), &facets), "{t:.2} deg is within half a degree of the least");
    }
}

#[test]
fn a_lean_turns_off_a_wall_the_ball_is_touching() {
    // A wall the ball rides, facing away from the holder's wall: a lean
    // straight away from the holder's wall would swing the flute into it.
    let n = {
        let (x, y) = (-0.87f64, 0.49f64);
        let l = x.hypot(y);
        p(x / l, y / l, 0.0)
    };
    let w = p(n.y, -n.x, 0.0);
    let c0 = p(0.0, 15.0, R);
    let at = |s: f64, z: f64| p(c0.x - R * n.x + s * w.x, c0.y - R * n.y + s * w.y, z);
    let mut facets = floor_and_wall(30.0);
    // As tall as the flute and the shank's foot, under the holder's column
    // (the verifier's law (c) stands the holder in a vertical column).
    facets.extend(rect(at(-40.0, -5.0), at(40.0, -5.0), at(40.0, 15.0), at(-40.0, 15.0)));
    let tips = [p(c0.x - 2.0 * w.x, c0.y - 2.0 * w.y, 0.0), p(c0.x + 2.0 * w.x, c0.y + 2.0 * w.y, 0.0)];
    let out = upright_tilt(&path(&tips), &facets, R, &TOOL, 30.0, INSET).unwrap();
    let cuts: Vec<&Move> = out.moves.iter().filter(|m| m.kind != MoveKind::Rapid && m.to.z < 1.0).collect();
    assert!(!cuts.is_empty());
    for m in cuts {
        let a = m.axis.expect("posed");
        assert!(a[1] < 0.0, "away from the holder's wall: {a:?}");
        assert!(a[0] * n.x + a[1] * n.y >= -1e-9, "never toward the wall the ball rides: {a:?}");
        assert!(clear(centre(m), a, &facets));
    }
}

#[test]
fn the_lean_eases_at_the_rate_along_the_cut() {
    let facets = floor_and_wall(30.0);
    let tips = [p(-20.0, -20.0, 0.0), p(-20.0, 15.0, 0.0), p(20.0, 15.0, 0.0)];
    let out = upright_tilt(&path(&tips), &facets, R, &TOOL, 30.0, INSET).unwrap();
    let mut prev: Option<(Point3, [f64; 3])> = None;
    let mut widest = 0.0f64;
    for m in out.moves.iter().filter(|m| m.kind != MoveKind::Rapid && m.to.z < 1.0) {
        let (c, a) = (centre(m), m.axis.expect("posed"));
        assert!(clear(c, a, &facets));
        widest = widest.max(lean_deg(a));
        if let Some((pc, pa)) = prev {
            let d = c - pc;
            let turn = (pa[0] * a[0] + pa[1] * a[1] + pa[2] * a[2]).clamp(-1.0, 1.0).acos().to_degrees();
            assert!(turn <= RATE * d.dot(d).sqrt() + 1e-6, "turned {turn:.3} deg over {:.3} mm", d.dot(d).sqrt());
        }
        prev = Some((c, a));
    }
    assert!(widest > 5.0, "the wall made it lean: {widest:.2}");
}

#[test]
fn a_wall_no_lean_inside_the_cap_clears_refuses_by_name() {
    let err = upright_tilt(&path(&[p(-20.0, 15.0, 0.0), p(20.0, 15.0, 0.0)]), &floor_and_wall(20.0), R, &TOOL, 10.0, INSET)
        .unwrap_err()
        .to_string();
    assert!(err.contains("holder touches the part at move 1") && err.contains("10 deg"), "{err}");
}

#[test]
fn the_reach_judge_names_the_first_move_whose_holder_meets_a_wall_and_passes_one_it_clears() {
    // Upright beside the 150 tall wall at y 30: the holder (judged 23 wide of the axis) reaches it from the ball
    // 15 away, not from one 2 away from the middle (28 off the wall); the shank (judged 5.96) reaches neither.
    let near = path(&[p(-20.0, -2.0, 0.0), p(20.0, -2.0, 0.0), p(20.0, 15.0, 0.0)]);
    assert_eq!(upright_touch(&near, &floor_and_wall(30.0), R, &TOOL, INSET), Some((2, "holder")));
    let far = path(&[p(-20.0, -2.0, 0.0), p(20.0, -2.0, 0.0)]);
    assert_eq!(upright_touch(&far, &floor_and_wall(30.0), R, &TOOL, INSET), None);
    // A shank wider than the ball meets the wall first, and is named.
    let wide = Shank { shank_r: 9.0, ..TOOL };
    assert_eq!(upright_touch(&path(&[p(0.0, 22.0, 0.0), p(5.0, 22.0, 0.0)]), &floor_and_wall(30.0), R, &wide, INSET), Some((1, "shank")));
}

/// A run whose climbs chain station to station: each climb, eased on,
/// lifts the next station into a lean that touches, so the poses settle
/// only after as many rounds as the chain is long - more than the eight
/// a fixed count of rounds allowed, which refused the run at its first
/// station. Station 0 needs 20.5 deg; station k touches in a band just
/// above where its neighbour's climb eases it.
#[test]
fn a_long_chain_of_climbs_settles_and_a_refusal_names_its_own_station() {
    let lean = |a: [f64; 3]| a[2].clamp(-1.0, 1.0).acos().to_degrees();
    let band = |k: usize| {
        let e = 20.5 - 2.0 * k as f64;
        if k == 1 { (18.4, 18.7) } else { (e + 0.25 * (k as f64 - 1.0) - 0.1, e + 0.25 * (k as f64 - 1.0) + 0.2) }
    };
    let clear = |c: Point3, a: [f64; 3]| {
        let (k, t) = (c.x.round() as usize, lean(a));
        match k {
            0 => t >= 20.4,
            1..=11 => !(band(k).0 < t && t < band(k).1),
            _ => true,
        }
    };
    let st: Vec<Station> = (0..14)
        .map(|k| {
            let q = p(k as f64, 0.0, R);
            Station { kind: MoveKind::Feed, feed: Some(1000.0), from: q, to: q, mv: k }
        })
        .collect();
    let (mut theta, mut bearing) = (vec![0.0; st.len()], vec![f64::NAN; st.len()]);
    pose_run(&st, &clear, 30.0, &mut theta, &mut bearing).unwrap_or_else(|k| panic!("refused at station {k}: {theta:?}"));
    for (k, s) in st.iter().enumerate() {
        assert!(theta[k] <= 0.0 || clear(s.to, pose_of(theta[k], bearing[k])), "station {k} leans {} into a touch", theta[k]);
    }
    // The chain reached its far end: station 11 climbed out of its band.
    assert!(theta[11] >= band(11).1, "station 11 settled at {}: {theta:?}", theta[11]);

    // A station whose touch reaches the cap refuses as itself, not as the run's first.
    let capped = |c: Point3, a: [f64; 3]| if c.x.round() as usize == 5 { lean(a) <= band(5).0 } else { clear(c, a) };
    let (mut theta, mut bearing) = (vec![0.0; st.len()], vec![f64::NAN; st.len()]);
    assert_eq!(pose_run(&st, &capped, 30.0, &mut theta, &mut bearing), Err(5));
}
