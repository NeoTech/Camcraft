//! Pins of the places where the facet read (#8165) asks ONE point or ONE ray:
//! the point that says whether a facet is cut in its middle, and the rays
//! that say on which side a point stands. Each has parts whose edges and
//! steps stand just there: a wall as high as the flute is long, an edge on a
//! cone's flank, a tool on the plane of a step. Then the bounds that the law
//! states: on a long move, in a closed station beside an open one, for a
//! short and for a hair-thin flute.
//! Our own fixtures; no vendor material.

use super::*;
use crate::verify::rotary_body::{Body, Pose, Read};
use crate::verify::rotary_geom::{cross, unit};
use crate::verify::rotary_pose::Swing;
use crate::verify::rotary_skin::Skin;

/// `q` turned by `deg` about X.
fn spin(q: P, deg: f64) -> P {
    let (s, c) = deg.to_radians().sin_cos();
    [q[0], c * q[1] - s * q[2], s * q[1] + c * q[2]]
}

/// A bar whose outline is `wide` to X 0 and `slim` past it: squares by their
/// half widths, with the step's face in the plane X 0.
fn stepped(wide: f64, slim: f64) -> Vec<Triangle> {
    let at = |x: f64, h: f64, i: usize| {
        let (y, z) = flats(h)[i % 4];
        Point3::new(x, y, z)
    };
    let mut f = Vec::new();
    for i in 0..4 {
        let mut quad = |a: Point3, b: Point3, c: Point3, d: Point3| f.extend([Triangle::new(a, b, c), Triangle::new(a, c, d)]);
        quad(at(-10.0, wide, i), at(-10.0, wide, i + 1), at(0.0, wide, i + 1), at(0.0, wide, i));
        quad(at(0.0, wide, i), at(0.0, wide, i + 1), at(0.0, slim, i + 1), at(0.0, slim, i));
        quad(at(0.0, slim, i), at(0.0, slim, i + 1), at(10.0, slim, i + 1), at(10.0, slim, i));
    }
    for (x, h) in [(-10.0, wide), (10.0, slim)] {
        f.extend([[0, 1, 2], [0, 2, 3]].map(|[i, j, k]| Triangle::new(at(x, h, i), at(x, h, j), at(x, h, k))));
    }
    f
}

/// Whether `read` strikes the facets of `mesh` on a move that does not turn,
/// with each station taken as closed, or as open: a facet alone has no side.
fn touches((mesh, whole): (&[Triangle], bool), read: &Read, size: (f64, f64, f64), [from, to]: [P; 2], a: P) -> bool {
    let skin = Skin::build(mesh);
    let closed = |_: V3| whole;
    let [o, u, e1, e2] = [[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    let target = Target { skin: &skin, judged: &skin, o, u, across: (e1, e2), top: skin.widest(o, u), closed: &closed };
    let angles = crate::cl::axis_to_angles(a);
    target.strikes(read, size, &Cut { from, to, way: &Swing::Letters(angles, angles) })
}

/// [`touches`] for a tool with the budget [`B`].
fn tool_touches(mesh: &[Triangle], t: &Cutter, ends: [P; 2], a: P) -> bool {
    touches((mesh, true), &rotary_body::read(t, B), (t.flute_len, t.radius, B), ends, a)
}

#[test]
fn a_wall_as_high_as_the_flute_is_long_is_held_at_every_angle() {
    // The flute is 1.95 mm past its budget in the wall at X 1, whose upper
    // edge stands at the flute's own upper end, or a hair beside it. At one
    // of the two sides the wall's diagonal runs clear of the tool.
    let tools = [tool(3.0, 3.0, 20.0), tool(3.0, 1.0, 20.0), tool(3.0, 0.0, 20.0), Cutter { tip_angle: 90.0, ..tool(3.0, 0.0, 20.0) }];
    let up = [0.0, 0.0, 1.0];
    for high in [20.0, 20.0 - 5e-7, 20.0 - 5e-8, 20.0 + 5e-7, 19.9] {
        let wall = prism(&[(-20.0, -5.0), (20.0, -5.0), (20.0, high), (-20.0, high)], 1.0, 10.0);
        for (k, t) in tools.iter().enumerate() {
            for side in [-15.0, 15.0] {
                let ends = |reach: f64, deg: f64| [side - reach, side + reach].map(|y| spin([0.0, y, 0.0], deg));
                let held = |reach: f64| {
                    (0..360)
                        .filter(|deg| {
                            let deg = f64::from(*deg);
                            let turn = |q: Point3| pt(spin([q.x, q.y, q.z], deg));
                            let part: Vec<Triangle> = wall.iter().map(|f| Triangle::new(turn(f.a), turn(f.b), turn(f.c))).collect();
                            tool_touches(&part, t, ends(reach, deg), spin(up, deg))
                        })
                        .count()
                };
                assert_eq!((held(0.0), held(1.0)), (360, 360), "tool {k} at Y {side}, a wall to {high}: standing and on a move");
                assert!(by_facets(&wall, t, ends(1.0, 0.0), [up; 2], B), "tool {k} at Y {side}, a wall to {high}: on the part's own stations");
            }
        }
    }
}

#[test]
fn an_edge_on_the_flank_of_a_cone_does_not_hide_the_facet_behind_it() {
    // A point of 90 degrees and a plane through its axis at Z 1.5: the
    // facet's own edge stands on the flank or a hair inside it, the facet
    // goes on through the body from there.
    let body = Body::Cone { k: 1.0, b: B, r: 2.95, top: 3.0 };
    for deg in [20.0f64, 30.0, 44.0, 46.0, 60.0, 80.0] {
        let (s, c) = deg.to_radians().sin_cos();
        let x = -(1.5 - B * 2f64.sqrt()) / (1.0 + s / c);
        for hair in [5e-7, 1e-9, 0.0, -5e-7] {
            let on = |t: f64, y: f64| [x + (hair + t) * c, y, 1.5 + x * s / c + (hair + t) * s];
            for far in [-20.0, 0.0, 20.0] {
                let facet = Triangle::new(pt(on(0.0, -20.0)), pt(on(0.0, 20.0)), pt(on(60.0, far)));
                assert!(touches((&[facet], false), &Read::Body(body), (3.0, 3.0, B), [[0.0; 3]; 2], [0.0, 0.0, 1.0]), "{deg} degrees, {hair}");
            }
        }
    }
}

/// The lowest level of `body` on the facet `t`, by nested thirds: the level
/// is convex, and so is its least over one side of the facet.
fn least_level(pose: &Pose, body: &Body, t: [P; 3]) -> f64 {
    let thirds = |f: &dyn Fn(f64) -> f64| {
        let (mut a, mut b) = (0.0f64, 1.0f64);
        for _ in 0..60 {
            let (m, n) = (a + (b - a) / 3.0, b - (b - a) / 3.0);
            if f(m) <= f(n) { b = n } else { a = m }
        }
        f(0.5 * (a + b))
    };
    thirds(&|u| {
        thirds(&|w| {
            let w = w * (1.0 - u);
            pose.level(body, [0, 1, 2].map(|k| t[0][k] + u * (t[1][k] - t[0][k]) + w * (t[2][k] - t[0][k]))).0
        })
    })
}

#[test]
fn a_facet_in_the_body_is_met_wherever_its_edges_stand() {
    let mut g = Dice(77_165);
    let (mut deep, mut out) = (0, 0);
    for i in 0..4_000 {
        let top = g.f(1.5, 6.0);
        let body = match i % 4 {
            0 => Body::Round { f: 0.0, zc: 1.0, c: 0.95, top },
            1 => Body::Round { f: 0.6, zc: 0.4, c: 0.35, top },
            2 => Body::Round { f: 0.95, zc: B, c: 0.0, top },
            _ => Body::Cone { k: 1.0, b: B, r: g.f(0.5, 8.0), top },
        };
        let a = unit([g.f(-1.0, 1.0), g.f(-1.0, 1.0), g.f(-1.0, 1.0)]).expect("an axis");
        let pose = Pose { tip: [0.0; 3], a };
        // A plane by its normal: across the axis, along it, or any.
        let any = unit([g.f(-1.0, 1.0), g.f(-1.0, 1.0), g.f(-1.0, 1.0)]).expect("a way");
        let across = unit(cross(a, any)).expect("across");
        let n = [any, across, a][i / 4 % 3];
        // The facet's first edge runs through a point of the body's skin, or
        // a hair beside it; its third corner stands past the body or not.
        let far = pose.far(&body, unit([g.f(-1.0, 1.0), g.f(-1.0, 1.0), g.f(-1.0, 1.0)]).expect("a way"));
        let skin = add_s(far, a, g.f(-1.0, 1.0).round() * g.f(0.0, 1.0));
        let p = add_s(skin, any, g.f(-1.0, 1.0).round() * [5e-7, 1e-9][i % 2]);
        let d = unit(cross(n, [a, any, across][i / 12 % 3])).unwrap_or(across);
        let e = cross(n, d);
        let t = [add_s(p, d, -g.f(0.5, 20.0)), add_s(p, d, g.f(0.5, 20.0)), add_s(add_s(p, e, g.f(-20.0, 20.0)), d, g.f(-3.0, 3.0))];
        let low = least_level(&pose, &body, t);
        let met = touches((&[Triangle::new(pt(t[0]), pt(t[1]), pt(t[2]))], false), &Read::Body(body), (top, 9.0, B), [pose.tip; 2], a);
        // A plane clears what stands up to 0.0001 mm behind it.
        if low < -2e-4 {
            deep += 1;
            assert!(met, "facet {i}: {low} in the body");
        } else if low > 1e-9 {
            out += 1;
            assert!(!met, "facet {i}: {low} from the body");
        }
    }
    assert!(deep > 1_000 && out > 300, "{deep} in, {out} out");
}

#[test]
fn a_point_on_the_plane_of_a_step_stands_in_the_part() {
    let part = stepped(10.0, 6.0);
    let skin = Skin::build(&part);
    for deg in 0..90 {
        let (s, c) = f64::from(deg).to_radians().sin_cos();
        let across = ([0.0, c, s], [0.0, -s, c]);
        for x in [-10.0 + 1e-3, -1.0, -1e-9, 0.0, 1e-9, 1.0, 10.0 - 1e-3] {
            for (y, z) in [(0.0, 0.0), (0.0, 2.0), (-5.0, 5.0), (1.0, -3.0)] {
                assert!(skin.holds([x, y, z], across), "{x} {y} {z} at {deg} degrees: in it");
            }
            if x.abs() > 1e-4 {
                assert_eq!(skin.holds([x, 0.0, 8.0], across), x < 0.0, "{x}: over the slim end, in the wide one");
            }
            assert!(!skin.holds([x, 3.0, 11.0], across), "{x}: over both");
        }
    }
}

#[test]
fn a_flute_on_the_plane_of_a_step_is_held() {
    let part = stepped(10.0, 6.0);
    let up = [[0.0, 0.0, 1.0]; 2];
    // Thinner than the budget, 4 mm deep at the step's own station; moving
    // down into it, and standing there.
    for z in [2.0, 4.0, 5.5] {
        let t = tool(0.05, 0.05, 10.0);
        assert!(by_facets(&part, &t, [[0.0, 0.0, z]; 2], up, 0.1), "thin, standing at Z {z}");
        assert!(by_facets(&part, &t, [[0.0, 0.0, 12.0], [0.0, 0.0, z]], up, 0.1), "thin, down to Z {z}");
    }
    // All in the part, its middle on that plane at the end of the move.
    let t = tool(1.0, 1.0, 3.0);
    for from in [-3.0, 0.0, 3.0] {
        assert!(by_facets(&part, &t, [[from, 0.0, 1.0], [0.0, 0.0, 1.0]], up, B), "all in the part, from X {from}");
    }
}

#[test]
fn a_cut_on_a_long_move_is_held_at_any_length() {
    // A rib 0.002 mm thin far along a move, 0.007 mm past the budget.
    for long in [300.0, 700.0, 3_000.0, 20_000.0] {
        for i in 0..40 {
            let x = long * (0.05 + 0.0225 * f64::from(i));
            let rib = prism(&flats(6.0), x, x + 0.002);
            let t = tool(0.06, 0.06, 10.0);
            let held = |deep: f64| tool_touches(&rib, &t, [[0.0, 0.0, 6.0 - deep], [long, 0.0, 6.0 - deep]], [0.0, 0.0, 1.0]);
            assert!(held(B + 0.007), "{long} mm, a rib at {x}");
            assert!(!held(B - 0.001), "{long} mm, a rib at {x}: inside the budget");
        }
    }
}

#[test]
fn a_cut_in_a_closed_station_beside_an_open_one_is_held() {
    // A bar whose end face lacks a facet over a pocket in its first
    // millimetre: the long facets of its flats run through the open stations
    // and the closed ones, and the tool stands in both.
    let mut part = prism(&flats(6.0), -8.0, 8.0);
    // A patch from X -8 to -7 on the flat that faces down, without its facets.
    let low = |t: &Triangle| [t.a, t.b, t.c].iter().all(|q| q.z == -6.0);
    part.retain(|t| !low(t));
    let q = |x: f64, y: f64| Point3::new(x, y, -6.0);
    part.extend([Triangle::new(q(-7.0, -6.0), q(-7.0, 6.0), q(8.0, 6.0)), Triangle::new(q(-7.0, -6.0), q(8.0, 6.0), q(8.0, -6.0))]);
    let t = tool(1.0, 1.0, 10.0);
    let up = [[0.0, 0.0, 1.0]; 2];
    for i in 0..40 {
        // The flute's end over the open stations and up to 0.9 mm of the
        // closed ones, 0.2 mm deep.
        let x = -7.6 + 0.01 * f64::from(i);
        assert!(by_facets(&part, &t, [[x, -4.0, 5.5], [x + 0.2, -4.0, 5.5]], up, B), "from X {x}");
    }
    for x in [-7.9, -7.75] {
        // The ball 0.3 mm deep is 0.66 mm wide on each side at the flat; here
        // it ends before X -7.
        assert!(!by_facets(&part, &t, [[x, -4.0, 5.7 + B]; 2], up, B), "at X {x}: open stations alone");
    }
}

#[test]
fn a_flute_shorter_than_its_budget_and_a_hair_wider_than_it_are_read_by_their_axis() {
    let part = prism(&flats(6.0), -4.0, 4.0);
    let up = [[0.0, 0.0, 1.0]; 2];
    for (name, t) in [("short", tool(3.0, 0.0, 0.05)), ("as wide", tool(0.1, 0.1, 10.0)), ("a hair wider", tool(0.1 + 1e-7, 0.1, 10.0)), ("two hairs wider", tool(0.1 + 1e-6, 0.1, 10.0))] {
        let held = |z: f64| by_facets(&part, &t, [[0.07, 0.03, z], [0.17, 0.03, z]], up, 0.1);
        assert_eq!((held(3.0), held(5.95)), (true, false), "{name}");
    }
}
