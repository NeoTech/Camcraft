//! #8908: only a probe that is one plain touch goes over the stock beside its block. Each
//! other mode of "Probe work offset" has the path and the answer of `main`: the margin over
//! its own stock or the clearance of the user, with no reading of the way down at the post.
//! Gate map: covers app::operation::probe_plain and app::operation::probe_way_now.
//! Provenance: our own blocks, our own numbers; the documents are the ones of our
//! pre-review of the ninth version.

use super::*;
use camcraft_app::probing::{ProbeDir as D, ProbeMode as M};

/// The words of the refusal of this change.
const WAY: &str = "the way down to its touch";

/// Each mode and direction, for a block of 44 x 44; the plain touch is the first.
const MODES: [(M, D, [f64; 2]); 16] = [
    (M::Face, D::ZNeg, [0.0; 2]),
    (M::Face, D::XPos, [0.0; 2]),
    (M::Face, D::XNeg, [0.0; 2]),
    (M::Face, D::YPos, [0.0; 2]),
    (M::Face, D::YNeg, [0.0; 2]),
    (M::Edge, D::XPos, [0.0; 2]),
    (M::Edge, D::YNeg, [0.0; 2]),
    (M::Corner, D::XPos, [0.0; 2]),
    (M::Bore, D::ZNeg, [0.0; 2]),
    (M::Boss, D::ZNeg, [0.0; 2]),
    (M::RectBoss, D::ZNeg, [44.0, 44.0]),
    (M::RectBoss, D::ZNeg, [44.0, 0.0]),
    (M::RectBoss, D::ZNeg, [0.0, 44.0]),
    (M::RectPocket, D::ZNeg, [20.0, 20.0]),
    (M::RectPocket, D::ZNeg, [20.0, 0.0]),
    (M::RectPocket, D::ZNeg, [0.0, 20.0]),
];

/// The setup probe with another mode, and with the clearance of the user where there is one.
fn mode(world: &World, h: &mut History, (to, along, across): (M, D, [f64; 2]), asked: Option<f64>) {
    let mut params = model::operation_of(world, &model::find_by_name(world, "ProbeWCS1").expect("the probe")).expect("op").params;
    if let OpParams::Probe { mode, dir, radius, size, clearance_z, .. } = &mut params {
        (*mode, *dir, *radius, *size) = (to, along, if to == M::Bore { 8.0 } else { 22.0 }, across);
        *clearance_z = asked.map_or(*clearance_z, Height::fixed);
    }
    h.execute(world, EditOperationParams::new(world, "ProbeWCS1", params).expect("a mode"));
}

/// Makes the path again; the places where it goes down from its start, and that start.
fn made(world: &World, h: &mut History) -> (usize, f64) {
    path_of(world, h).expect("the probe");
    let e = model::find_by_name(world, "ProbeWCS1").expect("the probe");
    let cache = model::toolpath_of(world, &e).expect("a path");
    let start = cache.path.start().expect("a start").z;
    (cache.path.moves.iter().filter(|m| m.from.z == start && m.to.z < start).count(), start)
}

/// How often a probe goes down.
fn downs(mode: M, size: [f64; 2]) -> usize {
    match mode {
        M::Face | M::Edge | M::Bore | M::RectPocket => 1,
        M::Corner => 2,
        M::Boss => 4,
        M::RectBoss => 2 * size.iter().filter(|s| **s > 0.0).count(),
    }
}

/// The blocks of the 60 that raises the plain touch from 33 to 85. Each other mode stays at
/// 33 and is refused for the 60, as on `main`, also where the block of Setup1 is so low (2)
/// that the probe could go down at each place; with a clearance of 85 by the user, no
/// reading of this change holds it.
#[test]
fn only_the_plain_touch_is_raised() {
    let (world, mut h) = over_the_sixty(5.0, None);
    for of in MODES {
        mode(&world, &mut h, of, None);
        let plain = of == MODES[0];
        assert_eq!(made(&world, &mut h), (downs(of.0, of.2), if plain { 85.0 } else { 33.0 }), "{of:?}");
        let why = post_of(&world).err();
        assert_eq!(why.is_none(), plain, "{of:?} {why:?}");
// The law of the first rapid, or the one of the shank and the holder: both are of `main`.
        assert!(why.is_none_or(|why| why.contains("standing to Z60 ") || why.contains("under the stock top at Z60.000")), "{of:?}");
    }
    grown(&world, &mut h, 2.0);
    for of in MODES {
        mode(&world, &mut h, of, None);
        assert_eq!(made(&world, &mut h).1, if of == MODES[0] { 85.0 } else { 33.0 }, "{of:?}");
    }
    for of in MODES {
        mode(&world, &mut h, of, Some(85.0));
        grown(&world, &mut h, 5.0);
        assert_eq!(made(&world, &mut h).1, 85.0, "{of:?}");
        grown(&world, &mut h, 50.0);
        let all = posting::verify_report(&world).problems.join("\n");
        assert!(!all.contains(WAY), "{of:?} {all}");
    }
}

/// Setup1 cuts its block of 44 x 44 from 50 to 40, and the probe of Setup2 takes that stock.
fn a_block_cut_from_50_to_40() -> (World, History) {
    let (world, mut h) = two(None, StockSource::Own);
    off(&world, &mut h);
    block(&world, &mut h, "Setup1", [44.0, 44.0, 50.0]);
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate"));
    h.execute(&world, CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, face(40.0, 90.0)).expect("face"));
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("generates"));
    pick(&world, &mut h, "Setup2", StockSource::FromPrevious);
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup2"), true).expect("the probe"));
    body(&world, &mut h, 60.0);
    (world, h)
}

/// Setup1 cuts its block of 44 x 44 from 50 to 40, and Setup2 takes that stock. A probe that
/// starts 25 over the 40 is the one of `main`, also where it touches under the top: `main`
/// posts it, and so does this change. The start is under the uncut 50 + 25.
#[test]
fn a_boss_that_a_cut_made_lower_posts_as_before() {
    let (world, mut h) = a_block_cut_from_50_to_40();
    for of in MODES {
        for asked in [45.0, 55.0, 64.0, 66.0] {
            mode(&world, &mut h, of, Some(asked));
            assert_eq!(made(&world, &mut h), (downs(of.0, of.2), asked.max(65.0)), "{of:?} {asked}");
            let all = posting::verify_report(&world).problems.join("\n");
            assert!(!all.contains(WAY), "{of:?} {asked}: {all}");
            if matches!(of.0, M::Boss | M::RectBoss) {
                // The program of `main`, also the height that it states: the clearance of the user.
                let program = post_of(&world).unwrap_or_else(|why| panic!("{of:?} {asked}: {why}"));
                assert!(program.contains(&format!("G43 H01 Z{asked}.\n")), "{of:?} {asked}: {program}");
            }
        }
    }
}

/// What only a changed file says: the path is current for the operation as it is now.
fn called_current(world: &World) {
    let e = model::find_by_name(world, "ProbeWCS1").expect("the probe");
    let mut op = model::operation_of(world, &e).expect("op");
    op.stamp = camcraft_app::operation::op_stamp(world, &op, "ProbeWCS1");
    e.entity_view(world).set(op);
    assert_eq!(on_record(world).0, OpStatus::Ok);
}

/// An edit of the mode after the raise makes the path Stale, and no way out gives it. Where
/// a file calls it current for a boss with the clearance of before, the 60 refuses that
/// clearance, so the path is a raised one: its way is read, and the block of 50 holds it.
/// Where the boss asks for the height of the path itself, it posts, as on `main`.
#[test]
fn a_raised_path_whose_operation_is_a_boss_now_does_not_post() {
    let (world, mut h) = over_the_sixty(5.0, None);
    let boss = (M::Boss, D::ZNeg, [0.0; 2]);
    mode(&world, &mut h, boss, None);
    assert_eq!(on_record(&world), (OpStatus::Stale, 85.0));
    assert!(each_way_out(&world).iter().all(Option::is_some));
    assert!(each_way_out(&reopened(&world)).iter().all(Option::is_some));
    grown(&world, &mut h, 50.0);
    called_current(&world);
    refused(&world);
    mode(&world, &mut h, boss, Some(85.0));
    called_current(&world);
    posts(&world);
    mode(&world, &mut h, MODES[0], Some(5.0));
    assert_eq!(on_record(&world).0, OpStatus::Stale);
    assert_eq!(made(&world, &mut h), (1, 33.0));
}

/// The path of a clearance of the user, over a block that a cut made lower: 90 over 40, and
/// uncut the block stands to 50 over the touch. A file calls it current for a boss, with
/// the same clearance or a lower one. `main` posts both, and nothing raised the path.
#[test]
fn a_path_that_nothing_raised_posts_for_another_mode_too() {
    let (world, mut h) = a_block_cut_from_50_to_40();
    mode(&world, &mut h, MODES[0], Some(90.0));
    assert_eq!(made(&world, &mut h), (1, 90.0));
    for asked in [90.0, 45.0] {
        mode(&world, &mut h, (M::Boss, D::ZNeg, [0.0; 2]), Some(asked));
        called_current(&world);
        posts(&world);
    }
}

/// The limit of that: 90 of the user over the 60, with the block of 50 in the way, called
/// current for a boss whose clearance the 60 refuses. The heights are the ones of a raise.
#[test]
fn a_changed_file_with_the_heights_of_a_raise_is_read_as_one() {
    let (world, mut h) = over_the_sixty(50.0, Some(90.0));
    assert_eq!(on_record(&world), (OpStatus::Ok, 90.0));
    posts(&world);
    mode(&world, &mut h, (M::Boss, D::ZNeg, [0.0; 2]), Some(5.0));
    called_current(&world);
    assert!(each_way_out(&world).iter().all(|why| why.as_deref().is_some_and(|why| why.contains("to Z90.000") && why.contains(WAY))));
}

/// The place of the touch: the user can type another target, and move the zero, and the
/// probe has a longer stylus. The path goes down over the middle of the stock, and that is
/// the place that is read: a hold of 50 beside it is in the way there.
#[test]
fn the_place_that_is_read_is_the_place_of_the_touch() {
    let (world, mut h) = over_the_sixty(5.0, None);
    let e = model::find_by_name(&world, "ProbeWCS1").expect("the probe");
    let mut params = model::operation_of(&world, &e).expect("op").params;
    if let OpParams::Probe { target, inset, .. } = &mut params {
        (*target, *inset) = ([9.0, 20.0, 3.0], 7.0);
    }
    h.execute(&world, EditOperationParams::new(&world, "ProbeWCS1", params).expect("a target"));
    assert_eq!(made(&world, &mut h), (1, 85.0));
    let at = model::toolpath_of(&world, &e).expect("a path").path;
    assert!(at.moves.iter().all(|m| (m.to.x, m.to.y) == (0.0, 0.0)), "the middle of the block");
    grown(&world, &mut h, 50.0);
    refused(&world);
    // A stylus that is 10 longer has its holder over the 50.
    let mut long = catalog_tool("PRB-0400");
    (long.flute_len, long.shank_len, long.holder_d, long.holder_len) = (30.0, 15.0, 60.0, 30.0);
    h.execute(&world, ChangeTool::new(&world, "PRB-0400", long).expect("a longer stylus"));
    assert_eq!(made(&world, &mut h), (1, 85.0));
    posts(&world);
}
