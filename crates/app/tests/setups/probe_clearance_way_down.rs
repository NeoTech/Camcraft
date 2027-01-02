//! #8908: the setup probe is raised only when it can go down from there to its
//! touch. Where a block that the law of the first rapid reads stands over the
//! touch, or in the way of the probe body, the clearance stays, and the post
//! refuses the first rapid as it does with no raise.
//! Gate map: covers app::operation::probe_way_down and app::operation::setup_probe_aim.
//! Provenance: our own blocks, our own numbers.

use super::*;

#[path = "probe_clearance_way_now.rs"]
mod way_now;
#[path = "probe_clearance_spindle.rs"]
mod spindle;

/// In one hold: Setup1 (a block of 20, a Face), Setup2 (the own block `second`, no
/// operation), and Setup3 that takes that stock, with the probe.
fn a_carried_block_that_no_cut_shows(second: Size) -> (World, History) {
    let (world, mut h) = two(Some(19.5), StockSource::Own);
    off(&world, &mut h);
    next(&world, &mut h, "Setup2", "Setup3", Some(StockSource::FromPrevious));
    probe_in(&world, &mut h, "Setup3", 2);
    block(&world, &mut h, "Setup2", second);
    (world, h)
}

/// The simulation knows only the block of Setup1, so the touch is on it. The law
/// reads the block of 75, which stands over that touch. From 100 the probe would
/// go down into it. A clearance under that block, or on it, stays, and is refused.
#[test]
fn a_block_over_the_touch_keeps_the_clearance_and_the_refusal() {
    let (world, mut h) = a_carried_block_that_no_cut_shows([80.0, 80.0, 75.0]);
    for (z, start, says) in [(45.0, 45.0, "under the stock top at Z75.000"), (5.0, 19.5 + OVER, "under the stock top at Z75.000"), (75.001, 75.001, "on the stock top at Z75.000")] {
        clearance(&world, &mut h, z);
        assert_eq!(path_of(&world, &mut h), Ok((19.5, start)), "clearance {z}");
        let why = post_of(&world).expect_err("under the block, or on it");
        assert!(why.contains("ProbeWCS1: the first rapid (move 0)") && why.contains(says), "{z}: {why}");
    }
}

/// Setup2 has a block of 120. Setup3 in that hold has an own block of 20 high and
/// `2 * half` wide, and the probe. The block of 120 stands round it.
fn in_a_well(half: f64) -> (World, History) {
    let (world, mut h) = behind_an_empty_setup([80.0, 80.0, 120.0], [2.0 * half, 2.0 * half, 20.0]);
    high_ceiling(&world, &mut h);
    (world, h)
}

/// The twins: the same block in the reach of the shank, and a little past it. In its
/// reach it keeps the clearance; past it the probe is raised, and the program posts.
#[test]
fn a_block_past_the_reach_of_the_shank_does_not_stop_the_raise() {
    let probe = catalog_tool("PRB-0400");
    let reach = probe.shank_d * 0.5;
    assert!(20.0 + probe.flute_len < 115.0, "the block is as high as the shank");
    let (world, mut h) = in_a_well(reach - 1.0);
    assert_eq!(path_of(&world, &mut h), Ok((20.0, 20.0 + OVER)), "in the reach");
    let why = post_of(&world).expect_err("under the block");
    assert!(why.contains("operation ProbeWCS1: the shank or holder meets, in move 0 at Z45, stock that the setup before leaves standing to Z120"), "{why}");
    let (world, mut h) = in_a_well(reach + 0.5);
    assert_eq!(path_of(&world, &mut h), Ok((20.0, 120.0 + OVER)), "past the reach");
    assert_eq!(posted_way(&world), ["G00 X0. Y0.", "G00 G43 H01 Z145."]);
}

/// Three setups in one hold, each with an own block. The one of `drilled` has a
/// hole of 6 deep, and Setup3 the probe. Nobody picked the own stock of Setup3: `main`
/// refuses a probe on a picked one that has other cuts (#9854), and says that first.
fn three_own_blocks(sizes: [Size; 3], drilled: usize) -> (World, History) {
    let (world, mut h) = two(None, StockSource::Own);
    off(&world, &mut h);
    next(&world, &mut h, "Setup2", "Setup3", None);
    for (setup, size) in ["Setup1", "Setup2", "Setup3"].into_iter().zip(sizes) {
        block(&world, &mut h, setup, size);
    }
    drilled_at(&world, &mut h, ["Setup1", "Setup2"][drilled], (-15.0, 0.0), (sizes[drilled][2], 6.0));
    probe_in(&world, &mut h, "Setup3", 2);
    (world, h)
}

/// The block of Setup1 has no operation and is `first` high. The law reads the 56
/// of Setup2, and only a note names the block of Setup1.
fn over_a_block_with_no_cut(first: f64) -> (World, History) {
    three_own_blocks([[120.0, 120.0, first], [80.0, 80.0, 56.0], [40.0, 40.0, 14.0]], 1)
}

/// Setup2 left 20 of the block of 120, and the own block of Setup3 is 75 high. The
/// simulation has only the 20, so the touch is in the own block, and the probe is
/// not raised over the 120.
#[test]
fn a_touch_in_the_own_block_keeps_the_clearance_and_the_refusal() {
    let (world, mut h) = three_own_blocks([[120.0, 120.0, 120.0], [80.0, 80.0, 20.0], [60.0, 60.0, 75.0]], 0);
    assert_eq!(path_of(&world, &mut h), Ok((20.0, 75.0 + OVER)));
    let why = post_of(&world).expect_err("under the block of 120");
    assert!(why.contains("ProbeWCS1: the first rapid (move 0)") && why.contains("under the stock top at Z120.000"), "{why}");
}

/// 25 over the 56 is on the block of 81. So the probe is not raised to it, and the
/// post refuses the start under the 56. Over a block of 80 the start is free.
#[test]
fn a_raise_does_not_end_on_a_block_that_no_cut_makes_known() {
    let (world, mut h) = over_a_block_with_no_cut(81.0);
    assert_eq!(path_of(&world, &mut h), Ok((14.0, 14.0 + OVER)));
    let why = post_of(&world).expect_err("under the block of 56");
    assert!(why.contains("ProbeWCS1: the first rapid") && why.contains("under the stock top at Z56.000"), "{why}");
    let (world, mut h) = over_a_block_with_no_cut(80.0);
    assert_eq!(path_of(&world, &mut h), Ok((14.0, 56.0 + OVER)));
    post_of(&world).expect("posts");
}

/// The same block of Setup1 beside the way: 64 high, and in the reach of the shank
/// past the narrow blocks of the setups after it. The law reads the 40 of Setup2,
/// which is lower than the shank, and 25 over it is over the 64 too.
#[test]
fn a_block_that_no_cut_makes_known_in_the_reach_of_the_shank_keeps_the_clearance() {
    let of = |first: f64| {
        let (world, mut h) = three_own_blocks([[120.0, 120.0, first], [80.0, 16.0, 40.0], [40.0, 16.0, 14.0]], 1);
        path_of(&world, &mut h)
    };
    assert_eq!(of(64.0), Ok((14.0, 14.0 + OVER)));
    assert_eq!(of(40.0), Ok((14.0, 40.0 + OVER)), "lower than the shank");
}

/// A hole of `deep` at `(x, y)` in `setup`, from the top of its block at `top`.
fn drilled_at(world: &World, h: &mut History, setup: &str, (x, y): (f64, f64), (top, deep): (f64, f64)) {
    h.execute(world, ActivateSetup::new(world, Some(setup)).expect("activate"));
    add_tool(world, h, "DR-0400");
    let mut hole = one_hole();
    if let OpParams::Drill { holes, clearance_z, .. } = &mut hole {
        (holes[0].xy.x, holes[0].xy.y, holes[0].entry_z, holes[0].floor_z) = (x, y, top, top - deep);
        *clearance_z = Height::fixed(150.0);
    }
    h.execute(world, CreateOperation::new(world, "Drill1", "DR-0400", SrcRef::Stock, hole).expect("drill"));
    h.execute(world, GenerateOperation::new(world, "Drill1").expect("generates"));
}

/// The catalog probe in the narrow own block of `last`, beside a block of 75 that no
/// operation cuts. `copied`: between the two is a setup with "Its own stock" whose
/// block nobody edited.
fn beside_a_block_with_no_cut(copied: bool) -> (World, History) {
    let (world, mut h) = two(None, StockSource::Own);
    off(&world, &mut h);
    let mut last = "Setup2";
    for (at, of) in [("Setup3", "Setup2"), ("Setup4", "Setup3")].into_iter().take(1 + usize::from(copied)) {
        next(&world, &mut h, of, at, Some(StockSource::Own));
        last = at;
    }
    let drilled = if copied { "Setup3" } else { "Setup2" };
    for (setup, size) in [("Setup1", [120.0, 130.0, 75.0]), (drilled, [16.0, 120.0, 60.0]), (last, [16.0, 62.0, 8.0])] {
        block(&world, &mut h, setup, size);
    }
    assert!(!copied || !camcraft_app::setup_stock::has_declared_stock(&world, Some("Setup2")), "nobody edited it");
    drilled_at(&world, &mut h, drilled, (0.0, 45.0), (60.0, 4.0));
    probe_in(&world, &mut h, last, 2);
    (world, h)
}

/// The block of 75 stands from 8 out, and the shank reaches 10. A stock that nobody
/// edited takes nothing of it away, and neither does the own block of the drilled
/// setup, which no copy stands for: each of the two jobs is refused as with no raise.
#[test]
fn a_stock_between_takes_nothing_of_a_block_away() {
    for copied in [true, false] {
        let (world, mut h) = beside_a_block_with_no_cut(copied);
        assert_eq!(path_of(&world, &mut h), Ok((8.0, 8.0 + OVER)), "copied {copied}");
        let why = post_of(&world).expect_err("under the block of 60");
        assert!(why.contains("ProbeWCS1: the first rapid (move 0)") && why.contains("under the stock top at Z60.000"), "{copied}: {why}");
    }
}

/// Setup2 has the copy that a new setup gets, and nobody edited it. After that the
/// block of Setup1 was made 75 high. The copy is an old one, and it declares nothing:
/// the block of 75 stands over the touch. The twin is the same block, set by the user.
#[test]
fn an_old_copy_in_the_setup_of_the_probe_takes_nothing_away() {
    let of = |edited: bool| {
        let (world, mut h) = two(None, StockSource::Own);
        off(&world, &mut h);
        let old = camcraft_app::model::stock_world_aabb_for(&world, Some("Setup2")).expect("the copy");
        let size = [old.max.x - old.min.x, old.max.y - old.min.y, old.max.z - old.min.z];
        assert!(size[0] > 20.0 && size[2] + OVER < 75.0, "{size:?}");
        block(&world, &mut h, "Setup1", [120.0, 130.0, 75.0]);
        if edited {
            block(&world, &mut h, "Setup2", size);
        }
        assert_eq!(camcraft_app::setup_stock::has_declared_stock(&world, Some("Setup2")), edited);
        drilled_at(&world, &mut h, "Setup1", (50.0, 50.0), (75.0, 4.0));
        probe_in(&world, &mut h, "Setup2", 2);
        path_of(&world, &mut h).map(|(touch, start)| (touch == size[2], start - touch))
    };
    assert_eq!(of(false), Ok((true, OVER)), "the copy");
    assert_eq!(of(true).map(|(top, over)| (top, over > OVER)), Ok((true, true)), "set by the user");
}

/// A stock 1000 long is simulated in cells of 0.98. The own block is 19.2 wide, `x` off
/// the middle, and the wall beside it is 0.4 in the reach of the shank, less than half
/// a cell. Each place of the block in the cells gives the same answer.
#[test]
fn a_wall_less_than_half_a_cell_in_the_reach_keeps_the_clearance() {
    assert_eq!(catalog_tool("PRB-0400").shank_d, 20.0);
    let of = |wide: f64, x: f64| {
        let (world, mut h) = two(None, StockSource::Own);
        off(&world, &mut h);
        block(&world, &mut h, "Setup1", [1000.0, 100.0, 60.0]);
        h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
        let at = camcraft_app::schema::Location { pos: Point3::new(x, 0.0, 0.0), ..Default::default() };
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: wide, dy: 40.0, dz: 15.0 }, at).expect("the own block"));
        drilled_at(&world, &mut h, "Setup1", (400.0, 0.0), (60.0, 4.0));
        probe_in(&world, &mut h, "Setup2", 2);
        path_of(&world, &mut h)
    };
    for x in [0.0, 0.2, 0.4, 0.6, 0.8] {
        assert_eq!(of(19.2, x), Ok((15.0, 15.0 + OVER)), "in the reach, {x} off");
        assert_eq!(of(20.4, x), Ok((15.0, 60.0 + OVER)), "past the reach, {x} off");
    }
}

/// A cancel in the read of the way ends the generation as a cancel. It is no answer
/// "clear", and no answer "not clear".
#[test]
fn a_cancel_in_the_read_of_the_way_is_a_cancel() {
    let (world, mut h) = in_a_well(20.0);
    assert_eq!(path_of(&world, &mut h), Ok((20.0, 120.0 + OVER)));
    let _flag = camcraft_motion::cancel::Scope::install(std::sync::Arc::new(true.into()));
    let why = camcraft_app::commands::StagedGeneration::new(&world, "ProbeWCS1").err().map(|e| e.to_string());
    assert!(why.as_deref().is_some_and(|w| w.contains("cancel")), "{why:?}");
}
