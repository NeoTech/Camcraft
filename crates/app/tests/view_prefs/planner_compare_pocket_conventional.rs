//! #7795: a conventional 2D Pocket on the V2 path planner, read against its
//! wall (no gouge), its floor (no uncut stock) and the old planner: both
//! cut the wall clockwise, and the stamp counts the pocket as planned by V2.
//! Provenance: our own tests, specced from the issue's "Done means".
//!
//! Gate map (#7795): covers app::operation (generate/v2/pocket).
//! Islands (#7791) are cut the climb way only: conventional is refused there.

use super::*;

fn conventional(p: &mut OpParams) {
    if let OpParams::Pocket { climb, .. } = p {
        *climb = false;
    }
}

#[test]
fn v2_conventional_pocket_neither_gouges_nor_leaves_stock_and_cuts_as_the_old_planner() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, mut h) = job(0.0, TOP, conventional);
    assert!(planned(&world), "#7795: the stamp counts a conventional pocket as planned by V2");
    let path = v2(&world, &mut h).expect("v2 plans conventional milling");
    check_cut(&path, &[5.5, FLOOR]);
    let held = verification_gate(&world);
    assert!(held.iter().any(|p| p.contains("experimental (DEBUGGING V2 PATHS)") && p.contains(OP)), "{held:?}");
    let blocking: Vec<_> = held.iter().filter(|p| !p.contains("experimental")).collect();
    assert!(blocking.is_empty(), "the existing checks pass the V2 path: {blocking:?}");

    // The old planner cuts the wall clockwise too; climb on V2 runs the other way.
    set_planner_choice(&world, false);
    let e = model::find_by_name(&world, OP).expect("op");
    let op = model::operation_of(&world, &e).expect("operation");
    let (old, _) = operation::generate(&world, &op, OP).expect("v1 generates");
    let (a, b) = (wall_turn(&old), wall_turn(&path));
    assert!(a < -3.0 && b < -3.0, "conventional: old {a}, v2 {b}");
    let (cw, mut hc) = job(0.0, TOP, |_| {});
    let climb = v2(&cw, &mut hc).expect("v2 climb");
    assert!(wall_turn(&climb) > 3.0 && (wall_turn(&climb) + b).abs() < 0.5, "the same wall the other way round");
}

/// The circles round an island (#7791) run the climb way only, so a
/// conventional pocket with an island is refused by name and never cut climb.
#[test]
fn v2_refuses_conventional_milling_round_an_island_by_name() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    for offset in [false, true] {
        let (world, mut h) = job(4.0, TOP, |p| {
            if offset {
                *p = operation::retype_params(p, OpType::Offset2D.ordinal());
            }
            if let OpParams::Pocket { climb, .. } | OpParams::Offset2D { climb, .. } = p {
                *climb = false;
            }
        });
        let e = v2(&world, &mut h).expect_err("refused");
        let want = if offset { "V2 2D Offset does not plan conventional milling of an area with islands" } else { "V2 pocket does not plan conventional milling of a pocket with islands" };
        assert!(e.contains(want), "{e}");
    }
}
