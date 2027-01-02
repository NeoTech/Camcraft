//! #8908: the spindle of the machine goes down with the probe. A block that stands past
//! the holder and in the reach of the spindle nose keeps the clearance, and the post
//! refuses the first rapid as it does with no raise. So does a spindle that is not stated. The pre-read of `79f3accc33` found
//! the job: the nose 23 deep in the stock of Setup1.
//! Gate map: covers app::operation::probe_way_down and app::operation::probe_way_now.
//! Provenance: our own blocks; the two machines are the ones that we ship.

use super::*;

/// The large mill as we ship it.
fn mount(world: &World, h: &mut History, machine: &str) {
    mount_as(world, h, machine, |_| ());
}

fn mount_as(world: &World, h: &mut History, machine: &str, edit: impl Fn(&mut camcraft_app::machine::Machine)) {
    let mut m = camcraft_app::machine::parse_mch(camcraft_app::posting::builtin_machine_text(machine).expect("the machine")).expect("reads");
    m.spindle_max = None; // the end mill of Setup1 is faster
    edit(&mut m);
    h.execute(world, LoadMachine::new(world, "its.mch".into(), Some(m)).expect("mounts"));
}

/// Setup1 is `wide` and cut to `cut`; the block of 15 of Setup2 is 60 wide, with the
/// probe of the catalog: 70 from its tip to the spindle nose, which is 150 wide.
fn beside(cut: f64, wide: f64, machine: bool) -> (World, History) {
    let (world, mut h) = same_hold([wide, wide, cut + 2.0], Some(cut), [60.0, 60.0, 15.0]);
    if machine {
        mount(&world, &mut h, "Doosan DNM 5700");
    }
    (world, h)
}

#[test]
fn a_block_in_the_reach_of_the_spindle_keeps_the_clearance_and_the_refusal() {
    let (world, mut h) = beside(108.0, 200.0, true);
    assert_eq!(path_of(&world, &mut h), Ok((15.0, 15.0 + OVER)));
    let why = post_of(&world).expect_err("under the block");
    assert!(why.contains("ProbeWCS1: the first rapid (move 0)") && why.contains("under the stock top at Z108.000"), "{why}");
}

/// The twin: the same block under the nose.
#[test]
fn a_block_under_the_spindle_does_not_stop_the_raise() {
    // The nose is at 84 at the end of the search, and the uncut block 2 over the cut.
    let (world, mut h) = beside(81.0, 200.0, true);
    assert_eq!(path_of(&world, &mut h), Ok((15.0, 81.0 + OVER)));
    post_of(&world).expect("under the nose");
}

/// A spindle with no stated size can reach each block: no machine, a machine that states no
/// body, and one that states only a narrow nose, 20 long, with a head of no stated size on it.
/// Nothing that stands over the place where the size ends is clear, and all under it is.
#[test]
fn a_spindle_that_is_not_stated_is_never_read_as_clear() {
    type Edit = fn(&mut camcraft_app::machine::Machine);
    let nose: Edit = |m| (m.spindle_d, m.spindle_len, m.spindle_nose_only) = (Some(50.0), Some(20.0), true);
    let none: Edit = |m| (m.spindle_d, m.spindle_len) = (None, None);
    for (case, edit, held, free) in [("no machine", None, 83.0, 81.0), ("no body", Some(none), 83.0, 81.0), ("nose only", Some(nose), 103.0, 101.0)] {
        for (cut, raised) in [(held, false), (free, true)] {
            let (world, mut h) = beside(cut, 200.0, false);
            if let Some(edit) = edit {
                mount_as(&world, &mut h, "Doosan DNM 5700", edit);
            }
            let start = if raised { cut } else { 15.0 } + OVER;
            assert_eq!(path_of(&world, &mut h), Ok((15.0, start)), "{case} {cut}");
            match (post_of(&world), raised) {
                (Ok(_), true) => {}
                (Err(why), false) => assert!(why.contains("ProbeWCS1: the first rapid (move 0)") && why.contains("under the stock top"), "{case} {cut}: {why}"),
                (post, _) => panic!("{case} {cut}: {post:?}"),
            }
        }
    }
}

/// The two jobs of the review of `d241dc7308`. The nose is at 84 at the touch, and the walls
/// of a higher block are 30 from the probe. `main` refuses both, and so does this.
#[test]
fn the_two_jobs_of_the_review_are_refused_as_on_main() {
    let deep = |machine: Option<&str>, first: Size, cut: f64, own: Size| {
        let (world, mut h) = same_hold(first, Some(cut), own);
        if let Some(machine) = machine {
            mount(&world, &mut h, machine);
            assert!(camcraft_app::fixture_housing::housing_of(camcraft_app::machine::of_setup(&world, Some("Setup2")).1.as_ref()).is_none());
        }
        assert_eq!(path_of(&world, &mut h), Ok((15.0, 15.0 + OVER)), "{machine:?}");
        let why = post_of(&world).expect_err("under the block");
        assert!(why.contains("ProbeWCS1: the first rapid (move 0)") && why.contains(&format!("under the stock top at Z{cut:.3}")), "{machine:?}: {why}");
    };
    deep(None, [200.0, 200.0, 110.0], 108.0, [60.0, 60.0, 15.0]);
    deep(Some("Tormach 770M"), [80.0, 80.0, 311.5], 311.0, [60.0, 90.0, 15.0]);
}

/// A raised path that was made for a narrow spindle, before this machine was mounted.
#[test]
fn a_raised_path_is_refused_on_a_machine_whose_spindle_is_in_the_way() {
    let narrow = || {
        let (world, mut h) = beside(108.0, 200.0, false);
        mount_as(&world, &mut h, "Doosan DNM 5700", |m| m.spindle_d = Some(50.0));
        assert_eq!(path_of(&world, &mut h), Ok((15.0, 108.0 + OVER)));
        (world, h)
    };
    // As we ship it, and with no stated body.
    for stated in [true, false] {
        let (world, mut h) = narrow();
        mount_as(&world, &mut h, "Doosan DNM 5700", |m| m.spindle_d = m.spindle_d.filter(|_| stated));
        let why = post_of(&world).expect_err("the nose goes into the block");
        assert!(why.contains("the way down to its touch at Z15.000 is not clear"), "{stated}: {why}");
    }
}

/// Setup1 is a block `first` high with no operation, past the narrow blocks of the setups
/// after it. The law of the first rapid reads only the 82 of Setup2, which is under the nose
/// (83 at the end of the search), and 25 over it is over the block of Setup1 too.
fn empty_setup_under_the_nose(first: f64, machine: bool) -> (World, History) {
    let (world, mut h) = three_own_blocks([[200.0, 200.0, first], [80.0, 60.0, 82.0], [60.0, 60.0, 14.0]], 1);
    if machine {
        mount(&world, &mut h, "Doosan DNM 5700");
    }
    (world, h)
}

/// The block of a setup with no operation is in the way of the nose too, when the path is
/// made and when it gets higher after that.
#[test]
fn an_uncut_block_of_an_empty_setup_in_the_reach_of_the_spindle_is_in_the_way() {
    let (world, mut h) = empty_setup_under_the_nose(105.0, true);
    assert_eq!(path_of(&world, &mut h), Ok((14.0, 14.0 + OVER)));
    let why = post_of(&world).expect_err("the nose would go 22 into the block");
    assert!(why.contains("ProbeWCS1: the first rapid (move 0)") && why.contains("under the stock top at Z82.000"), "{why}");
    // The twins: a block under the nose, with the spindle stated and not.
    for (first, machine) in [(80.0, true), (80.0, false)] {
        let (world, mut h) = empty_setup_under_the_nose(first, machine);
        assert_eq!(path_of(&world, &mut h), Ok((14.0, 82.0 + OVER)), "{first} {machine}");
        post_of(&world).unwrap_or_else(|why| panic!("{first} {machine}: {why}"));
    }
    let (world, mut h) = empty_setup_under_the_nose(5.0, true);
    assert_eq!(path_of(&world, &mut h), Ok((14.0, 82.0 + OVER)));
    block(&world, &mut h, "Setup1", [200.0, 200.0, 105.0]);
    let why = post_of(&world).expect_err("the kept path");
    assert!(why.contains("the way down to its touch at Z14.000 is not clear"), "{why}");
}

/// A carried block that is tilted by `deg`. Its face goes through the touch and is over it at
/// one side of the ball, so the ball would meet it there first.
#[test]
fn a_touch_on_a_slanted_block_keeps_the_clearance_and_the_refusal() {
    for deg in [10.0, 44.0] {
        let (world, mut h) = two(None, StockSource::Own);
        off(&world, &mut h);
        block(&world, &mut h, "Setup1", [40.0, 130.0, 5.0]);
        block(&world, &mut h, "Setup2", [16.0, 160.0, 20.0]);
        drilled_at(&world, &mut h, "Setup2", (0.0, 70.0), (20.0, 2.0));
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-3.0, -3.0, 0.0), Point3::new(3.0, 3.0, 3.0))));
        next(&world, &mut h, "Setup2", "Setup3", None);
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup3", [deg, 0.0, 0.0]).expect("tilt"));
        pick(&world, &mut h, "Setup3", StockSource::FromPrevious);
        probe_in(&world, &mut h, "Setup3", 2);
        clearance(&world, &mut h, 5.0);
        let (touch, start) = path_of(&world, &mut h).expect("the probe");
        let over = camcraft_app::setup_stock::effective_stock_aabb(&world, Some("Setup3")).expect("the tilted block").max.z;
        assert!((start - touch - OVER).abs() < 1e-6, "{deg}: raised from {touch} to {start}, under {over}");
        if start <= over {
            let why = post_of(&world).expect_err("under the high side");
            assert!(why.contains("ProbeWCS1: the first rapid (move 0)"), "{deg}: {why}");
        }
    }
}

/// The own stock has a column far from the touch, over the spindle nose. `main` starts the
/// probe 25 over the whole own stock, also under a lower clearance of the user. That is no
/// raise, so the rule of the spindle does not hold it: the program posts as on `main`.
#[test]
fn a_high_part_of_the_own_stock_is_no_raise_and_posts_as_on_main() {
    for (high, stated) in [(108.0, false), (81.0, false), (108.0, true)] {
        let (world, mut h) = same_hold([60.0, 60.0, 12.0], None, [60.0, 60.0, 15.0]);
        let low = cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(170.0, 30.0, 15.0));
        let column = cube(Point3::new(150.0, -30.0, 15.0), Point3::new(170.0, 30.0, high));
        let blank = Mesh::from_facets(low.facets.iter().chain(column.facets.iter()).copied().collect());
        model_block(&world, &mut h, "Setup2", "blank", blank);
        if stated {
            mount(&world, &mut h, "Doosan DNM 5700");
        }
        clearance(&world, &mut h, 20.0);
        assert_eq!(path_of(&world, &mut h), Ok((15.0, high + OVER)), "{high} {stated}");
        post_of(&world).unwrap_or_else(|why| panic!("{high} {stated}: {why}"));
    }
}

/// A probe that the user pointed at a part beside the stock. The part is 110 high and no block
/// of the setup, so the way down does not read it: there is no raise, and the post refuses the
/// clearance as on `main` (pre-read 8293813050 of `2dd3ffa914`).
#[test]
fn a_probe_that_is_pointed_at_a_part_is_not_raised() {
    let (world, mut h) = same_hold([60.0, 60.0, 12.0], None, [60.0, 60.0, 15.0]);
    h.execute(&world, ImportModel::from_mesh("tall", cube(Point3::new(40.0, -20.0, 0.0), Point3::new(80.0, 20.0, 110.0))));
    path_of(&world, &mut h).expect("the probe of the stock");
    post_of(&world).expect("over its own block");
    let at_the_part = camcraft_app::commands::EditOperationLinks::new(&world, "ProbeWCS1", None, Some(SrcRef::Entity("tall".into())));
    h.execute(&world, at_the_part.expect("another source"));
    let (touch, start) = path_of(&world, &mut h).expect("the probe");
    assert!(start <= touch + OVER + 1e-6, "raised from {touch} to {start}");
    let why = post_of(&world).expect_err("under the top of the part");
    assert!(why.contains("ProbeWCS1: the first rapid (move 0)") && why.contains("Z110.000"), "{why}");
}

/// A holder of 60 long with no stated diameter: how wide it is, nobody knows, so a block that is
/// higher than its lower end (84) stops the raise. One that is lower does not.
#[test]
fn a_holder_with_no_stated_diameter_is_never_read_as_clear() {
    for (cut, raised) in [(108.0, false), (83.0, false), (81.0, true)] {
        let (world, mut h) = beside(cut, 200.0, false);
        let mut probe = catalog_tool("PRB-0400");
        (probe.holder_d, probe.holder_len) = (0.0, 60.0);
        h.execute(&world, camcraft_app::commands::ChangeTool::new(&world, "PRB-0400", probe).expect("the holder"));
        let start = if raised { cut } else { 15.0 } + OVER;
        assert_eq!(path_of(&world, &mut h), Ok((15.0, start)), "{cut}");
        assert_eq!(post_of(&world).is_ok(), raised, "{cut}: {:?}", post_of(&world));
    }
}
