//! #7794: the pass start side, the helix pitch and the entry order of the V2
//! 2D Pocket, read against the old planner (the pins of #3752 and #3750 on
//! #7794). Provenance: our own tests, specced from the issue and its pins.
//!
//! Gate map (#7794): covers app::operation (generate/v2/pocket).

use super::*;

/// An edit of the defaults of the job.
type Edit = fn(&mut OpParams);

fn set_side(side: PassStart) -> impl FnOnce(&mut OpParams) {
    move |p| {
        if let OpParams::Pocket { pass_start, strategy, .. } = p {
            (*pass_start, *strategy) = (side, PocketStrategy::Waterline);
        }
    }
}

/// The pitch (drop per turn, mm) of each helix of `path`: each run of
/// descending arcs under the clearance plane.
fn pitches(path: &Toolpath) -> Vec<f64> {
    let tau = std::f64::consts::TAU;
    let sweep = |m: &Move| {
        let Some(arc) = &m.arc else { return 0.0 };
        let c = arc.center;
        let (a0, a1) = ((m.from.y - c.y).atan2(m.from.x - c.x), (m.to.y - c.y).atan2(m.to.x - c.x));
        let s = if arc.ccw { (a1 - a0).rem_euclid(tau) } else { (a0 - a1).rem_euclid(tau) };
        if s < 1e-9 { tau } else { s }
    };
    let (mut out, mut drop, mut turn) = (Vec::new(), 0.0, 0.0);
    for m in &path.moves {
        if m.arc.is_some() && m.from.z > m.to.z + 1e-9 {
            (drop, turn) = (drop + m.from.z - m.to.z, turn + sweep(m));
        } else if turn > 0.0 {
            out.push(drop / turn * tau);
            (drop, turn) = (0.0, 0.0);
        }
    }
    if turn > 0.0 {
        out.push(drop / turn * tau);
    }
    out
}

/// The v1 path of the job of `world`, generated directly.
fn old(world: &World) -> Toolpath {
    set_planner_choice(world, false);
    let e = model::find_by_name(world, OP).expect("op");
    let op = model::operation_of(world, &e).expect("operation");
    operation::generate(world, &op, OP).expect("v1 generates").0
}

/// Pin 1 of #3752 on #7794: the start side changes only the order. The V2
/// rings grow from the helix out, the order of Inside: Inside plans the path
/// of Auto, move for move, so the same rings, and neither gouges nor leaves
/// stock. Outside is refused by name (its first ring is a slot of the full
/// tool width at the wall); the old planner plans each side. Pin 2: no
/// ramp along a pass - each descent in the stock is a helix arc around the
/// entry or a straight plunge.
#[test]
fn v2_pocket_plans_the_inside_start_side_as_auto_and_refuses_outside_by_name() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, mut h) = job(0.0, TOP, set_side(PassStart::Auto));
    let auto = v2(&world, &mut h).expect("auto plans");
    let (world, mut h) = job(0.0, TOP, set_side(PassStart::Inside));
    let inside = v2(&world, &mut h).expect("inside plans");
    assert_eq!(inside, auto, "Inside plans the rings of Auto");
    check_cut(&inside, &[5.5, FLOOR]);
    assert!(planned(&world), "the stamp waits for the V2 path of Inside");
    v1(&world, &mut h);
    for m in inside.moves.iter().filter(|m| m.kind != MoveKind::Rapid && m.to.z < m.from.z - 1e-9 && m.to.z < TOP) {
        let xy = (m.to.x - m.from.x).hypot(m.to.y - m.from.y);
        let helix = m.arc.as_ref().is_some_and(|a| ((m.from.x - a.center.x).hypot(m.from.y - a.center.y) - 1.5).abs() < 1e-6);
        assert!(helix || xy < 1e-9, "a ramp along a pass: {m:?}");
    }
    let (world, mut h) = job(0.0, TOP, set_side(PassStart::Outside));
    let e = v2(&world, &mut h).expect_err("outside");
    assert!(e.contains("V2 pocket") && e.contains("pass start side Outside"), "{e}");
    assert!(!planned(&world), "no V2 path of Outside can exist");
    v1(&world, &mut h);
}

/// The helix pitch: V2 descends each level's helix by the pitch that the old
/// planner reads there - the entry's pitch or angle, and after the first
/// level of a Helix transition the transition's pitch; the old planner
/// descends by the same pitch, rounded to whole turns (never steeper); each
/// V2 path neither gouges nor leaves stock.
#[test]
fn v2_pocket_helix_descends_by_the_pitch_of_the_old_planner() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let of_angle = |deg: f64| std::f64::consts::TAU * 1.5 * deg.to_radians().tan();
    let cases: [(Edit, [f64; 2]); 3] = [
        (|p| if let OpParams::Pocket { links, .. } = p { links.approach.helix_pitch = 0.6 }, [0.6, 0.6]),
        (|p| if let OpParams::Pocket { links, .. } = p { links.approach.helix_angle = 4.0 }, [of_angle(4.0); 2]),
        (
            |p| {
                if let OpParams::Pocket { links, .. } = p {
                    (links.approach.helix_pitch, links.transition, links.helix_pitch) = (0.6, Some(Entry3D::Helix), 0.8);
                }
            },
            [0.6, 0.8],
        ),
    ];
    for (edit, want) in cases {
        let (world, mut h) = job(0.0, TOP, edit);
        let path = v2(&world, &mut h).expect("v2 plans the pitch");
        check_cut(&path, &[5.5, FLOOR]);
        assert!(planned(&world), "the stamp waits for the V2 path");
        let (new, was) = (pitches(&path), pitches(&old(&world)));
        assert_eq!(new.len(), 2, "one helix for each level: {new:?}");
        for (g, w) in new.iter().zip(want) {
            assert!((g - w).abs() < 1e-4, "v2 pitch {g}, want {w}: {new:?}");
        }
        // The old planner rounds each helix up to whole turns: its pitch is
        // the pitch asked or a little less (0.5625 for 0.6 over 4.5 mm).
        assert_eq!(was.len(), 2, "the old planner: one helix for each level: {was:?}");
        for (g, w) in was.iter().zip(want) {
            assert!(*g <= w + 1e-6 && *g > 0.85 * w, "the old planner's pitch {g}, asked {w}: {was:?}");
        }
    }
}

/// Pin 3 (the entry order of #3750): the V2 stock is solid (no cleared
/// column, no air path into a closed pocket), so the helix of the user
/// enters each level; a pre-drilled entry, a plunge, a ramp and an arc are
/// each refused by name, never flown as a plunge into solid. The old planner
/// plans each.
#[test]
fn v2_pocket_enters_by_the_entry_order_or_refuses_by_name() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, mut h) = job(0.0, TOP, |_| {});
    let path = v2(&world, &mut h).expect("the helix plans");
    // The first move under the top of each level's stock is the helix.
    for top in [TOP, 5.5] {
        let first = path.moves.iter().find(|m| m.to.z < top - 1e-9);
        assert!(first.is_some_and(|m| m.kind != MoveKind::Rapid && m.arc.is_some()), "the first descent under Z{top} is the helix: {first:?}");
    }
    let cases: [(Edit, &str); 4] = [
        (|p| if let OpParams::Pocket { links, .. } = p { links.approach.predrilled = true }, "pre-drilled entry"),
        (|p| if let OpParams::Pocket { entry, .. } = p { *entry = Entry3D::Plunge }, "enters by a helix only"),
        (|p| if let OpParams::Pocket { entry, .. } = p { *entry = Entry3D::Ramp }, "enters by a helix only"),
        (|p| if let OpParams::Pocket { entry, .. } = p { *entry = Entry3D::Arc }, "enters by a helix only"),
    ];
    for (edit, want) in cases {
        let (world, mut h) = job(0.0, TOP, edit);
        let e = v2(&world, &mut h).expect_err(want);
        assert!(e.contains("V2 pocket") && e.contains(want), "{want}: {e}");
        assert!(!planned(&world), "{want}: no V2 path can exist");
        v1(&world, &mut h);
    }
}
