//! #8908: a raised setup probe is read again at each post. An edit of a block that no
//! operation cuts does not make its path stale, so the way down from the raised
//! clearance is proved against the document as it is then. A way that is not clear is
//! refused by name. A path that `main` makes too is not read.
//! Gate map: covers app::operation::probe_way_now and app::operation::probe_way_down.
//! Provenance: our own blocks, our own numbers; the first document is the one of our
//! pre-review of the eighth version.

use super::*;
use camcraft_app::commands::ChangeTool;

#[path = "probe_clearance_modes.rs"]
mod modes;

/// The words of the refusal, for the probe of these documents.
const NOT_CLEAR: &str = "operation ProbeWCS1: its clearance went over the stock beside its block, to Z85.000, and from there the way down to its touch at Z8.000 is not clear of the stock that stands in its setup now";

/// Setup1 has a block that is `first` high and no operation, Setup2 a block of 60 with
/// a drilled hole, and Setup3 a block of 8 with the probe. All generated.
fn over_the_sixty(first: f64, asked: Option<f64>) -> (World, History) {
    let (world, mut h) = two(None, StockSource::Own);
    off(&world, &mut h);
    next(&world, &mut h, "Setup2", "Setup3", Some(StockSource::Own));
    for (setup, size) in [("Setup1", [120.0, 130.0, first]), ("Setup2", [24.0, 120.0, 60.0]), ("Setup3", [24.0, 62.0, 8.0])] {
        block(&world, &mut h, setup, size);
    }
    drilled_at(&world, &mut h, "Setup2", (0.0, 50.0), (60.0, 4.0));
    probe_in(&world, &mut h, "Setup3", 2);
    body(&world, &mut h, 60.0);
    if let Some(z) = asked {
        clearance(&world, &mut h, z);
    }
    path_of(&world, &mut h).expect("the probe");
    (world, h)
}

/// The probe with a short shank and a holder of 30 long that is `wide`.
fn body(world: &World, h: &mut History, wide: f64) {
    let mut probe = catalog_tool("PRB-0400");
    (probe.flute_len, probe.shank_len, probe.holder_d, probe.holder_len) = (20.0, 15.0, wide, 30.0);
    h.execute(world, ChangeTool::new(world, "PRB-0400", probe).expect("the body"));
}

fn grown(world: &World, h: &mut History, high: f64) {
    block(world, h, "Setup1", [120.0, 130.0, high]);
}

/// The status and the start of the path on record, with no new generation.
fn on_record(world: &World) -> (OpStatus, f64) {
    let e = model::find_by_name(world, "ProbeWCS1").expect("the probe");
    (status(world, "ProbeWCS1"), model::toolpath_of(world, &e).expect("a path").path.start().expect("a start").z)
}

fn reopened(world: &World) -> World {
    let file = std::env::temp_dir().join(format!("camcraft-8908-now-{}-{:?}.camcraft", std::process::id(), std::thread::current().id()));
    camcraft_app::project::save(world, &file).expect("saves");
    let again = new_world();
    camcraft_app::project::load(&again, &file).expect("opens");
    let _ = std::fs::remove_file(&file);
    again
}

/// Each way out of the program: one file, one file for each setup, one for each
/// operation, the preview of the document, and verify.
fn each_way_out(world: &World) -> [Option<String>; 5] {
    let fanuc = builtin_post_text("Fanuc").expect("fanuc");
    [
        post_of(world).err(),
        posting::post_hold(world, false).err(),
        posting::post_hold(world, true).err(),
        posting::program_context(world, fanuc, None).err(),
        Some(posting::verify_report(world).problems.join("\n")).filter(|all| !all.is_empty()),
    ]
}

fn refused(world: &World) {
    for (k, why) in each_way_out(world).into_iter().enumerate() {
        assert!(why.as_deref().is_some_and(|w| w.contains(NOT_CLEAR)), "way out {k}: {why:?}");
    }
}

/// No way out gives the refusal of this change.
fn not_named(world: &World) {
    let ways = each_way_out(world);
    assert!(ways.iter().flatten().all(|why| !why.contains("the way down to its touch")), "{ways:?}");
}

fn posts(world: &World) {
    assert_eq!(each_way_out(world), [const { None }; 5]);
}

/// The block of Setup1 grows from 5 to 50 after the generation. The holder ends at 43
/// over the touch, so each way out refuses the path, also from the file. A new path has
/// the clearance of before the raise, and the law of the first rapid refuses that.
#[test]
fn a_block_that_grew_in_the_way_of_a_raised_probe_holds_each_way_out() {
    let (world, mut h) = over_the_sixty(5.0, None);
    assert_eq!(on_record(&world), (OpStatus::Ok, 60.0 + OVER));
    posts(&world);
    grown(&world, &mut h, 50.0);
    assert_eq!(on_record(&world), (OpStatus::Ok, 60.0 + OVER), "no stamp sees it");
    refused(&world);
    let again = reopened(&world);
    assert_eq!(on_record(&again), (OpStatus::Ok, 60.0 + OVER));
    refused(&again);
    assert_eq!(path_of(&world, &mut h), Ok((8.0, 8.0 + OVER)));
    let why = post_of(&world).expect_err("under the block of 60");
    assert!(why.contains("ProbeWCS1: the first rapid (move 0)") && why.contains("under the stock top at Z60.000"), "{why}");
}

/// The twins. A block that grew to under the holder leaves the way clear. An undo gives
/// the clear way back, and a redo takes it. A clearance that the user set to the same
/// height is no raise, and posts as before.
#[test]
fn a_way_that_is_still_clear_posts_and_so_does_a_clearance_of_the_user() {
    let (world, mut h) = over_the_sixty(5.0, None);
    grown(&world, &mut h, 42.1);
    refused(&world); // the search goes 1 under the touch
    grown(&world, &mut h, 41.9);
    posts(&world);
    grown(&world, &mut h, 50.0);
    refused(&world);
    assert!(h.undo(&world));
    posts(&world);
    assert!(h.redo(&world));
    refused(&world);
    let (world, mut h) = over_the_sixty(5.0, Some(85.0));
    grown(&world, &mut h, 50.0);
    assert_eq!(on_record(&world), (OpStatus::Ok, 85.0));
    posts(&world);
}

/// One body from boxes, each with two corners.
fn of_boxes(boxes: &[[[f64; 3]; 2]]) -> Mesh {
    let at = |p: [f64; 3]| Point3::new(p[0], p[1], p[2]);
    Mesh::from_facets(boxes.iter().flat_map(|[a, b]| cube(at(*a), at(*b)).facets.iter().copied().collect::<Vec<_>>()).collect())
}

/// The probe touches a plate of 6 between two rims of 14, and its margin is over the rims,
/// as on `main`. That is no raise. A block of Setup1 that is in the way of the holder, and
/// that no operation cuts, gives only the note of `main`, and the program posts.
#[test]
fn the_margin_over_a_rim_is_no_raise() {
    let (world, mut h) = two(None, StockSource::Own);
    block(&world, &mut h, "Setup1", [120.0, 130.0, 5.0]);
    let rims = [[[-20.0, -20.0, 0.0], [20.0, 20.0, 6.0]], [[-24.0, -20.0, 0.0], [-20.0, 20.0, 14.0]], [[20.0, -20.0, 0.0], [24.0, 20.0, 14.0]]];
    model_block(&world, &mut h, "Setup2", "blank", of_boxes(&rims));
    body(&world, &mut h, 60.0);
    clearance(&world, &mut h, 20.0);
    assert_eq!(path_of(&world, &mut h), Ok((6.0, 14.0 + OVER)));
    grown(&world, &mut h, 41.0);
    assert_eq!(on_record(&world), (OpStatus::Ok, 14.0 + OVER));
    posts(&world);
    // The same where Setup3 takes that stock and no operation cuts it.
    next(&world, &mut h, "Setup2", "Setup3", Some(StockSource::FromPrevious));
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup2"), false).expect("no probe"));
    probe_in(&world, &mut h, "Setup3", 2);
    clearance(&world, &mut h, 20.0);
    grown(&world, &mut h, 5.0);
    assert_eq!(path_of(&world, &mut h), Ok((6.0, 14.0 + OVER)));
    grown(&world, &mut h, 41.0);
    assert_eq!(on_record(&world), (OpStatus::Ok, 14.0 + OVER));
    not_named(&world);
}

/// Over a touch that a cut made in the stock that Setup3 takes, the margin is no raise too.
#[test]
fn the_margin_over_a_cut_touch_is_no_raise() {
    let (world, mut h) = two(None, StockSource::Own);
    off(&world, &mut h);
    next(&world, &mut h, "Setup2", "Setup3", Some(StockSource::FromPrevious));
    block(&world, &mut h, "Setup1", [120.0, 130.0, 5.0]);
    block(&world, &mut h, "Setup2", [40.0, 80.0, 8.0]);
    drilled_at(&world, &mut h, "Setup2", (-10.0, 35.0), (8.0, 4.0));
    probe_in(&world, &mut h, "Setup3", 2);
    let mut short = catalog_tool("PRB-0400");
    (short.flute_len, short.shank_len, short.holder_d, short.holder_len) = (10.0, 5.0, 60.0, 30.0);
    h.execute(&world, ChangeTool::new(&world, "PRB-0400", short).expect("a short body"));
    assert_eq!(path_of(&world, &mut h), Ok((8.0, 8.0 + OVER)));
    grown(&world, &mut h, 30.0);
    assert_eq!(on_record(&world), (OpStatus::Ok, 8.0 + OVER));
    posts(&world);
}

/// Cuts before a new hold did not make the touch: the margin over the rims of an own
/// stock is no raise there. `main` refuses this program for the holder in the block of 38.
#[test]
fn the_margin_over_a_rim_behind_a_cut_in_another_hold_is_no_raise() {
    let (world, mut h) = behind_an_empty_setup([80.0, 80.0, 5.0], [40.0, 40.0, 14.0]);
    let rims = [[[-20.0, -20.0, 0.0], [20.0, 20.0, 2.0]], [[-24.0, -20.0, 0.0], [-20.0, 20.0, 14.0]], [[20.0, -20.0, 0.0], [24.0, 20.0, 14.0]]];
    model_block(&world, &mut h, "Setup3", "blank", of_boxes(&rims));
    block(&world, &mut h, "Setup2", [80.0, 80.0, 38.0]);
    body(&world, &mut h, 60.0);
    clearance(&world, &mut h, 20.0);
    assert_eq!(path_of(&world, &mut h), Ok((2.0, 14.0 + OVER)));
    not_named(&world);
}

/// The same margin in two more places. First an own block over a hole that an operation cut
/// in the same hold: the probe touches the bottom of the hole, and the margin is over the
/// block. Then a stock that Setup3 takes, with an operation before it that cuts nothing.
#[test]
fn the_margin_over_a_hole_or_after_a_probe_is_no_raise() {
    let (world, mut h) = two(None, StockSource::Own);
    off(&world, &mut h);
    block(&world, &mut h, "Setup1", [80.0, 80.0, 14.0]);
    block(&world, &mut h, "Setup2", [40.0, 40.0, 14.0]);
    drilled_at(&world, &mut h, "Setup1", (0.0, 0.0), (14.0, 2.0));
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup2"), true).expect("the probe"));
    clearance(&world, &mut h, 20.0);
    let (touch, start) = path_of(&world, &mut h).expect("the probe");
    assert!(touch < 13.0 && start == 14.0 + OVER, "{touch} {start}");
    not_named(&world);

    let rims = [[[-20.0, -20.0, 0.0], [20.0, 20.0, 2.0]], [[-24.0, -20.0, 0.0], [-20.0, 20.0, 14.0]], [[20.0, -20.0, 0.0], [24.0, 20.0, 14.0]]];
    let (world, mut h) = two(None, StockSource::Own);
    off(&world, &mut h);
    next(&world, &mut h, "Setup2", "Setup3", Some(StockSource::FromPrevious));
    block(&world, &mut h, "Setup1", [120.0, 130.0, 5.0]);
    model_block(&world, &mut h, "Setup2", "blank", of_boxes(&rims));
    probe_in(&world, &mut h, "Setup3", 2);
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup2"), true).expect("the probe"));
    body(&world, &mut h, 60.0);
    clearance(&world, &mut h, 20.0);
    assert_eq!(path_of(&world, &mut h), Ok((2.0, 14.0 + OVER)));
    grown(&world, &mut h, 38.0);
    assert_eq!(on_record(&world), (OpStatus::Ok, 14.0 + OVER));
    not_named(&world);
}

/// Two stocks take a block down, each to its own top: the block of 60 stands to 40 only,
/// because the block of Setup2 is as wide. The small block of the probe is not.
#[test]
fn each_stock_takes_a_block_down_by_its_own_outline() {
    let (world, mut h) = two(None, StockSource::Own);
    off(&world, &mut h);
    next(&world, &mut h, "Setup2", "Setup3", Some(StockSource::Own));
    for (setup, size) in [("Setup1", [80.0, 120.0, 60.0]), ("Setup2", [80.0, 120.0, 40.0]), ("Setup3", [24.0, 62.0, 8.0])] {
        block(&world, &mut h, setup, size);
    }
    drilled_at(&world, &mut h, "Setup1", (0.0, 50.0), (60.0, 4.0));
    probe_in(&world, &mut h, "Setup3", 2);
    body(&world, &mut h, 60.0);
    assert_eq!(path_of(&world, &mut h), Ok((8.0, 40.0 + OVER)));
}

/// The holder is the mounted body, also at the post: the record of the tool has one of 23,
/// which is clear, and the body that is mounted on it is 40 square.
#[test]
fn the_mounted_body_is_read_at_the_post() {
    let (world, mut h) = over_the_sixty(5.0, None);
    body(&world, &mut h, 23.0);
    let wide = cube(Point3::new(-20.0, -20.0, 35.0), Point3::new(20.0, 20.0, 65.0)).facets.to_vec();
    let mounted = camcraft_app::commands::ToolBodySpec { source: "wide".into(), facets: wide, axis: [0.0, 0.0, 1.0], offset: 0.0 };
    h.execute(&world, camcraft_app::commands::SetToolBody::new(&world, "PRB-0400", Some(mounted)).expect("mounts"));
    assert_eq!(path_of(&world, &mut h), Ok((8.0, 60.0 + OVER)));
    posts(&world);
    grown(&world, &mut h, 50.0);
    refused(&world);
}

/// Another body of the probe needs no reading at the post: its path is stale.
#[test]
fn another_holder_makes_the_path_stale() {
    let (world, mut h) = over_the_sixty(50.0, None);
    assert_eq!(on_record(&world), (OpStatus::Ok, 8.0 + OVER));
    body(&world, &mut h, 23.0);
    assert_eq!(path_of(&world, &mut h), Ok((8.0, 60.0 + OVER)));
    posts(&world);
    body(&world, &mut h, 60.0);
    assert_eq!(on_record(&world), (OpStatus::Stale, 60.0 + OVER));
    let verify = posting::verify_report(&world).problems.join("\n");
    assert!(!verify.is_empty() && !verify.contains("the way down to its touch"), "one reason: {verify}");
    assert!(post_of(&world).is_err_and(|why| why.contains("regenerate before posting")));
}
