//! #8172: an undersize wall on PICKED rings or runs cuts the picked wall
//! only. The tool keeps its full radius off every other wall of the part -
//! a wall never picked, which the gouge check (granting the undersize to
//! every wall) cannot tell from the picked one - or the operation is
//! refused by name, as main refused every negative stock on a model. And
//! an undersize within the tolerance of the tool radius, where the gouge
//! check has no radius left to see a dive, is refused at the door.
//!
//! Gate map (#8172): covers camcraft_app::operation (contour_sketch_open,
//! generate), camcraft_app::commands (field_refusal) and
//! camcraft_motion::machining2d (contour_undersize_reach, contour_run_side,
//! contour_params).
//!
//! Provenance: our own fixtures (two blocks, towers); a negative wall
//! allowance of published CAM practice, bounded by the tool radius. No
//! vendor material consulted.

use camcraft_app::geometry::Point3;

use super::wall_stock_deep::{cut, levels, params, world_of};
use super::*;

fn quad(p: [(f64, f64, f64); 4], out: [f64; 3], f: &mut Vec<Triangle>) {
    let q: Vec<Point3> = p.iter().map(|&(x, y, z)| Point3::new(x, y, z)).collect();
    for (a, b, c) in [(0, 1, 2), (0, 2, 3)] {
        let (u, v) = ((q[b].x - q[a].x, q[b].y - q[a].y, q[b].z - q[a].z), (q[c].x - q[a].x, q[c].y - q[a].y, q[c].z - q[a].z));
        let n = (u.1 * v.2 - u.2 * v.1, u.2 * v.0 - u.0 * v.2, u.0 * v.1 - u.1 * v.0);
        let up = n.0 * out[0] + n.1 * out[1] + n.2 * out[2] > 0.0;
        f.push(if up { Triangle::new(q[a], q[b], q[c]) } else { Triangle::new(q[a], q[c], q[b]) });
    }
}

/// One body: tower A x [-20, 0] to Z 10 and tower B x [g, g + 20] to Z
/// `hb` on a base to Z 2, along Y [-20, 20].
fn towers(g: f64, hb: f64) -> Vec<Triangle> {
    let mut f = Vec::new();
    let top = |a: f64, b: f64, z: f64, n: f64, f: &mut Vec<Triangle>| quad([(a, -20.0, z), (b, -20.0, z), (b, 20.0, z), (a, 20.0, z)], [0.0, 0.0, n], f);
    let side = |x: f64, z0: f64, z1: f64, n: f64, f: &mut Vec<Triangle>| quad([(x, -20.0, z0), (x, 20.0, z0), (x, 20.0, z1), (x, -20.0, z1)], [n, 0.0, 0.0], f);
    for (a, b) in [(-20.0, 0.0), (0.0, g), (g, g + 20.0)] {
        top(a, b, 0.0, -1.0, &mut f);
    }
    top(0.0, g, 2.0, 1.0, &mut f);
    top(-20.0, 0.0, 10.0, 1.0, &mut f);
    top(g, g + 20.0, hb, 1.0, &mut f);
    for (x, z0, z1, n) in [(-20.0, 0.0, 2.0, -1.0), (-20.0, 2.0, 10.0, -1.0), (0.0, 2.0, 10.0, 1.0), (g, 2.0, hb, -1.0), (g + 20.0, 0.0, 2.0, 1.0), (g + 20.0, 2.0, hb, 1.0)] {
        side(x, z0, z1, n, &mut f);
    }
    for (y, n) in [(-20.0, -1.0), (20.0, 1.0)] {
        for (a, b, z0, z1) in [(-20.0, 0.0, 0.0, 2.0), (0.0, g, 0.0, 2.0), (g, g + 20.0, 0.0, 2.0), (-20.0, 0.0, 2.0, 10.0), (g, g + 20.0, 2.0, hb)] {
            quad([(a, y, z0), (b, y, z0), (b, y, z1), (a, y, z1)], [0.0, n, 0.0], &mut f);
        }
    }
    f
}

/// Two disjoint blocks of one part, no base: A x [-20, 0] to Z 10 and
/// B x [g, g + 20] to Z `hb`, along Y [-20, 20].
fn two_blocks(g: f64, hb: f64) -> Vec<Triangle> {
    let mut f = Vec::new();
    for (x0, x1, h) in [(-20.0, 0.0, 10.0), (g, g + 20.0, hb)] {
        let o = rect(x0, -20.0, x1, 20.0);
        walls(&o, 0.0, h, true, &mut f);
        cap(&o, None, 0.0, false, &mut f);
        cap(&o, None, h, true, &mut f);
    }
    f
}

/// A's open top edge at x = 0.
fn a_edge(world: &World) -> Vec<GeoSel> {
    let e = model::find_by_name(world, "part").expect("part");
    let f = model::features_of(world, &e).expect("features");
    let id = feature::chains(&f)
        .into_iter()
        .find(|c| {
            let p = feature::chain_points(&f, c);
            !c.closed && p.len() >= 2 && p.iter().all(|q| q[0].abs() < 1e-9 && (q[2] - 10.0).abs() < 1e-9)
        })
        .map(|c| c.id)
        .expect("A's open edge at x 0");
    pick(FeatureSel::Chain(id))
}

/// How deep any move's tool (radius `r`, its column from the tip up) goes
/// into B, the block x [g, g + 20], y [-20, 20], below its top `hb`.
fn b_cut(t: &Toolpath, r: f64, g: f64, hb: f64) -> f64 {
    let mut worst: f64 = 0.0;
    for m in &t.moves {
        for (a, b) in m.segments3(0.002) {
            for k in 0..=20 {
                let s = f64::from(k) / 20.0;
                let (x, y, z) = (a.x + (b.x - a.x) * s, a.y + (b.y - a.y) * s, a.z + (b.z - a.z) * s);
                if z >= hb - 1e-6 {
                    continue;
                }
                let dx = (g - x).max(x - (g + 20.0)).max(0.0);
                let dy = (-20.0 - y).max(y - 20.0).max(0.0);
                worst = worst.max(r - dx.hypot(dy));
            }
        }
    }
    worst
}

fn radius(tool: &str) -> f64 {
    catalog().into_iter().find(|(n, _)| *n == tool).map(|(_, t)| t.geom().radius).expect("catalog")
}

#[test]
fn an_undersize_that_would_cut_a_wall_not_picked_is_refused_by_name() {
    // The tool rides between A and B: at the undersize its reach passes
    // B's wall by 0.2, 0.1 or 0.05 mm. At 0 every one of these is refused
    // (B is within the tool's reach); the undersize is refused too, by name.
    let rows = [
        ("EM-0600-4FL", 5.5, 10.0, -0.3),
        ("EM-0600-4FL", 5.8, 10.0, -0.1),
        ("EM-1000-4FL", 9.5, 10.0, -0.3),
        ("BB-1000-R1", 9.5, 10.0, -0.3),
        ("EM-1000-4FL", 9.8, 10.0, -0.1),
        ("BB-1000-R1", 9.8, 10.0, -0.1),
        ("EM-1000-4FL", 9.9, 6.0, -0.05),
        ("BB-1000-R1", 9.9, 6.0, -0.05),
    ];
    for (tool, g, hb, leave) in rows {
        for edge in [true, false] {
            let (world, mut h) = world_of(two_blocks(g, hb), tool);
            let src = SrcRef::Selection(if edge { a_edge(&world) } else { top_face(&world, 10.0) });
            let tag = format!("{tool} g {g} hb {hb} leave {leave} edge {edge}");
            match cut(&world, &mut h, tool, src, params(leave, 2.5, None)) {
                Ok((t, _)) => panic!("{tag}: generates, B cut {:.4} mm", b_cut(&t, radius(tool), g, hb)),
                Err(e) => assert!(e.contains("undersize wall:") && e.contains("beyond the picked wall"), "{tag}: {e}"),
            }
        }
    }
}

#[test]
fn an_undersize_that_reaches_no_other_wall_cuts_and_leaves_b_whole() {
    // B exactly at the tool's reach (Ø6 at -0.5 beside B at 5.5), and B
    // half a millimetre out of it: generated, B untouched.
    for (tool, g, leave) in [("EM-0600-4FL", 5.5, -0.5), ("EM-0600-4FL", 6.5, -0.5), ("EM-1000-4FL", 10.5, -0.3)] {
        for edge in [true, false] {
            let (world, mut h) = world_of(two_blocks(g, 10.0), tool);
            let src = SrcRef::Selection(if edge { a_edge(&world) } else { top_face(&world, 10.0) });
            let tag = format!("{tool} g {g} leave {leave} edge {edge}");
            let (t, w) = cut(&world, &mut h, tool, src, params(leave, 2.5, None)).unwrap_or_else(|e| panic!("{tag}: {e}"));
            assert_eq!(gouges(&w), 0, "{tag}: {w:?}");
            let b = b_cut(&t, radius(tool), g, 10.0);
            assert!(b <= 0.003, "{tag}: B cut {b} mm");
        }
    }
}

#[test]
fn an_undersize_on_towers_cuts_tower_a_only() {
    // A's top face picked, B on the same base. At 0 and -0.05 with Ø10 and
    // B 9.5 away, the ring stops at B's top (Z 6): B is within reach.
    let em = "EM-1000-4FL";
    for leave in [0.0, -0.05] {
        let (world, mut h) = world_of(towers(9.5, 6.0), em);
        let (t, w) = cut(&world, &mut h, em, SrcRef::Selection(top_face(&world, 10.0)), params(leave, 2.0, None)).expect("tower A generates");
        assert_eq!(gouges(&w), 0, "leave {leave}: {w:?}");
        assert_eq!(levels(&t).last().copied(), Some(6.0), "leave {leave}");
    }
    // Past B's top the undersize would cut B (0.2 / 1.5 mm): refused by
    // name, B lower or taller than A, the pick at 0 cut or empty.
    for (tool, g, hb, leave) in [(em, 9.5, 6.0, -0.3), ("BB-1000-R1", 9.5, 12.0, -0.3), ("BB-1000-R1", 6.0, 12.0, -2.5), ("BB-1000-R1", 6.0, 6.0, -2.5)] {
        let (world, mut h) = world_of(towers(g, hb), tool);
        let tag = format!("{tool} g {g} hb {hb} leave {leave}");
        match cut(&world, &mut h, tool, SrcRef::Selection(top_face(&world, 10.0)), params(leave, 2.0, None)) {
            Ok((t, _)) => panic!("{tag}: generates, B cut {:.4} mm", b_cut(&t, radius(tool), g, hb)),
            Err(e) => assert!(e.contains("undersize wall:"), "{tag}: {e}"),
        }
    }
    // The undersize opens room the pick lacks at 0 (B 9.7 away, Ø10 at
    // -0.5 stands 5.2 off B): cut to the base, B untouched.
    let bb = "BB-1000-R1";
    let (world, mut h) = world_of(towers(9.7, 6.0), bb);
    let (t, w) = cut(&world, &mut h, bb, SrcRef::Selection(top_face(&world, 10.0)), params(-0.5, 2.0, None)).expect("tower A generates");
    assert_eq!(gouges(&w), 0, "{w:?}");
    assert_eq!(levels(&t).last().copied(), Some(2.0));
    assert!(b_cut(&t, 5.0, 9.7, 6.0) <= 0.003, "B untouched: {}", b_cut(&t, 5.0, 9.7, 6.0));
}

fn with_tolerance(leave: f64, tol: f64) -> OpParams {
    let mut p = params(leave, 2.5, None);
    if let OpParams::Contour { tolerance, .. } = &mut p {
        *tolerance = tol;
    }
    p
}

#[test]
fn an_undersize_within_the_tolerance_of_the_radius_is_refused_at_the_door() {
    // The gouge check grants the undersize radially and the tolerance at
    // the tip: within the tolerance of r it has no radius left to see a
    // dive. The bound is the larger of the operation's tolerance and the
    // 0.01 mm gouge tolerance.
    let rows = [
        ("BB-1000-R1", 0.01, -4.995, true),
        ("BB-1000-R1", 0.01, -4.991, true),
        ("BB-1000-R1", 0.01, -4.99, true),
        ("BB-1000-R1", 0.01, -4.999, true),
        ("BB-1000-R1", 0.003, -4.995, true),
        ("BB-1000-R1", 0.003, -4.9973, true),
        ("BB-1000-R1", 0.01, -4.985, false),
        ("BB-0600-R1", 0.01, -2.995, true),
        ("BB-0600-R1", 0.01, -2.999, true),
        ("BB-0600-R1", 0.003, -2.9973, true),
        ("BB-0600-R1", 0.01, -2.985, false),
    ];
    for (tool, tol, leave, refused) in rows {
        let (world, _h) = world_of(bossed_base(), tool);
        let made = CreateOperation::new(&world, "C", tool, SrcRef::Selection(top_face(&world, 10.0)), with_tolerance(leave, tol));
        match made {
            Err(e) => assert!(refused && format!("{e:?}").contains("of the tool axis"), "{tool} tol {tol} leave {leave}: {e:?}"),
            Ok(_) => assert!(!refused, "{tool} tol {tol} leave {leave}: taken"),
        }
    }
    // The ball and chamfer mills meet the same bound (a 2D Contour takes
    // neither, so it is read at the law itself).
    for tool in ["BN-0600", "BN-1000", "CM-1000-90", "BB-0600-R1", "BB-1000-R1"] {
        let r = radius(tool);
        for tol in [0.01, 0.003] {
            for under in [r - 0.005, r - 0.01, r - 0.001, r - 0.0027] {
                assert!(camcraft_app::machining2d::wall_stock_refusal(-under, r, tol).is_some(), "{tool} tol {tol}: -{under} taken");
            }
            assert!(camcraft_app::machining2d::wall_stock_refusal(-(r - 0.015), r, tol).is_none(), "{tool} tol {tol}");
        }
    }
}
