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
pub(super) fn pitches(path: &Toolpath) -> Vec<f64> {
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
pub(super) fn old(world: &World) -> Toolpath {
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
/// planner reads there - the entry's pitch or angle; after the first level
/// of a Helix transition the transition's pitch; a pitch of 0 there the old
/// planner's own law (2 r a turn) - capped as the old planner caps it, in
/// whole turns over its drop of the level, then fitted in whole turns to the
/// V2 drop from the top plus the air. So each V2 helix takes at least one
/// whole turn, never starts over the clearance plane, and is never steeper
/// than the old planner's helix of the level; each V2 path neither gouges nor
/// leaves stock. Here the old planner drops 4.5 mm at each level: from the
/// plunge height 2 over the top at the first, from the plunge height 2 over
/// the level above at the second, after the lift. Its cap there is the least
/// of that drop's and of the 2.5 mm drop from the level above itself (a
/// keep-down link, or its stand-in). V2 drops 3 and 5.5 mm. A steep angle of
/// 89 degrees or a pitch of 500 started the helix 255 mm over the clearance
/// plane before.
#[test]
fn v2_pocket_helix_descends_by_the_pitch_of_the_old_planner() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let cases: [(&str, Edit, [f64; 2]); 6] = [
        // 0.6: the old planner 4.5/8, then the least of 2.5/5 and 4.5/8; V2 3/6 and 5.5/11.
        ("pitch 0.6", |p| if let OpParams::Pocket { links, .. } = p { links.approach.helix_pitch = 0.6 }, [0.5, 0.5]),
        // 4 degrees, 0.6591 a turn: the old planner 4.5/7, then the least of
        // 2.5/4 and 4.5/7; V2 3/5 and 5.5/9.
        ("angle 4", |p| if let OpParams::Pocket { links, .. } = p { links.approach.helix_angle = 4.0 }, [0.6, 5.5 / 9.0]),
        // Transition 0.8: at the second level the least of 2.5/4 and 4.5/6, V2 5.5/9.
        (
            "transition 0.8",
            |p| {
                if let OpParams::Pocket { links, .. } = p {
                    (links.approach.helix_pitch, links.transition, links.helix_pitch) = (0.6, Some(Entry3D::Helix), 0.8);
                }
            },
            [0.5, 5.5 / 9.0],
        ),
        // Transition 0: 2 r = 3 a turn at the second level, not the entry's
        // 0.6: the least of 2.5/1 and 4.5/2, V2 5.5/3.
        (
            "transition 0",
            |p| {
                if let OpParams::Pocket { links, .. } = p {
                    (links.approach.helix_pitch, links.transition, links.helix_pitch) = (0.6, Some(Entry3D::Helix), 0.0);
                }
            },
            [0.5, 5.5 / 3.0],
        ),
        // 89 degrees, 540 a turn: one whole turn of each drop, the old
        // planner 4.5/1, then the least of 2.5/1 and 4.5/1; V2 3/1 and 5.5/3.
        ("angle 89", |p| if let OpParams::Pocket { links, .. } = p { links.approach.helix_angle = 89.0 }, [3.0, 5.5 / 3.0]),
        ("pitch 500", |p| if let OpParams::Pocket { links, .. } = p { links.approach.helix_pitch = 500.0 }, [3.0, 5.5 / 3.0]),
    ];
    for (what, edit, want) in cases {
        let (world, mut h) = job(0.0, TOP, edit);
        let path = v2(&world, &mut h).expect(what);
        check_cut(&path, &[5.5, FLOOR]);
        assert!(planned(&world), "{what}: the stamp waits for the V2 path");
        let high = path.moves.iter().map(|m| m.from.z.max(m.to.z)).fold(f64::MIN, f64::max);
        assert!(high <= 20.0 + 1e-9, "{what}: a move at Z{high}, over the clearance plane Z20");
        let (new, was) = (pitches(&path), pitches(&old(&world)));
        assert_eq!(new.len(), 2, "{what}: one helix for each level: {new:?}");
        assert_eq!(was.len(), 2, "{what}: the old planner, one helix for each level: {was:?}");
        for ((g, w), v1) in new.iter().zip(want).zip(&was) {
            assert!((g - w).abs() < 1e-4, "{what}: v2 pitch {g}, want {w}: {new:?}");
            assert!(*g <= v1 * (1.0 + 1e-9), "{what}: v2 pitch {g}, steeper than the old planner's {v1}: {was:?}");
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

/// With an island V2 cuts circles along the centre line (#7791), which start
/// at the widest place and open from a helix of the ramp angle: Inside (from
/// the walls of the island out) and each helix pitch are refused by name, in
/// the name of the kind, and Auto with no pitch plans. The old planner plans
/// each of them.
#[test]
fn v2_with_an_island_refuses_inside_and_each_pitch_by_name() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    type Set = fn(&mut PassStart, &mut camcraft_app::links::Links);
    let pitch = "a helix pitch or a helix angle for";
    let cases: [(Set, Option<&str>); 5] = [
        (|_, _| {}, None),
        (|side, _| *side = PassStart::Inside, Some("the pass start side Inside with an island")),
        (|_, l| l.approach.helix_pitch = 0.6, Some(pitch)),
        (|_, l| l.approach.helix_angle = 4.0, Some(pitch)),
        (|_, l| (l.transition, l.helix_pitch) = (Some(Entry3D::Helix), 0.8), Some(pitch)),
    ];
    for (kind, lead) in [(OpType::Pocket, "V2 pocket"), (OpType::Offset2D, "V2 2D Offset")] {
        for (set, want) in cases {
            let (world, mut h) = job(4.0, TOP, |p| {
                *p = operation::retype_params(p, kind.ordinal());
                if let OpParams::Pocket { pass_start, links, .. } | OpParams::Offset2D { pass_start, links, .. } = p {
                    set(pass_start, links);
                }
            });
            match (v2(&world, &mut h), want) {
                (Ok(_), None) => {}
                (Err(e), Some(want)) => assert!(e.contains(lead) && e.contains(want), "{lead}, {want}: {e}"),
                (got, want) => panic!("{lead}: want the refusal {want:?}, got a path: {}", got.is_ok()),
            }
            v1(&world, &mut h);
        }
    }
}
