//! #8908: the law of the first rapid reads the blocks that a pattern folder shows
//! too (#9377). The setup probe is raised by the read that holds the post, and only
//! where such a block is not over its touch.
//! Gate map: covers app::operation::first_traverse_live (stock_over) and
//! app::operation::probe_way_down.
//! Provenance: our own blocks, our own numbers.

use super::*;
use camcraft_app::commands::CreatePatternFolder;
use camcraft_app::schema::PatternKind;

/// Setup1: a block of 60 x 60 x 20 with a hole, and in a folder the same hole in a
/// second block, 150 away along `dir`. Setup2 holds the part on its side and takes
/// that stock, so the second block stands 150 times the Y of `dir` higher or lower,
/// and 150 times its X beside the first one.
fn a_second_block(dir: Option<[f64; 2]>) -> (World, History) {
    let (world, mut h) = two(None, StockSource::FromPrevious);
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate"));
    add_tool(&world, &mut h, "DR-0400");
    let mut hole = one_hole();
    if let OpParams::Drill { holes, .. } = &mut hole {
        (holes[0].entry_z, holes[0].floor_z) = (20.0, 18.0);
    }
    h.execute(&world, CreateOperation::new(&world, "Drill1", "DR-0400", SrcRef::Stock, hole).expect("drill"));
    if let Some([x, y]) = dir {
        let kind = PatternKind::Linear { dir: [x, y, 0.0], count: 2, spacing: 150.0 };
        h.execute(&world, CreatePatternFolder::new(&world, &kind, Default::default(), &["Drill1".to_owned()]).expect("a folder"));
    }
    h.execute(&world, GenerateOperation::new(&world, "Drill1").expect("generates"));
    h.execute(&world, ImportModel::from_mesh("part", small_model(5.0)));
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [90.0, 0.0, 0.0]).expect("on its side"));
    pick(&world, &mut h, "Setup2", StockSource::FromPrevious);
    high_ceiling(&world, &mut h);
    (world, h)
}

/// The probe touches the first block. Where the second one stands higher, and 90
/// beside it, the law holds the clearance, and the probe goes 25 over the second
/// block. Where that one is lower, or there is none, the path is the one of before.
#[test]
fn the_probe_goes_over_a_second_block_that_only_a_pattern_folder_shows() {
    let (world, mut h) = a_second_block(None);
    let (touch, start) = path_of(&world, &mut h).expect("the probe");
    post_of(&world).expect("one block posts");
    let of = |y: f64| {
        let (world, mut h) = a_second_block(Some([0.6, y]));
        let path = path_of(&world, &mut h).expect("the probe");
        (path, post_of(&world).map(|_| posted_way(&world)[1].clone()))
    };
    let (up, down) = (of(0.8), of(-0.8));
    let (over, under) = if up.0.1 > down.0.1 { (up, down) } else { (down, up) };
    assert_eq!(under.0, (touch, start), "the second block is lower");
    assert_eq!(over.0.0, touch, "the touch stays on the first block");
    assert!((over.0.1 - (start + 120.0)).abs() < 1e-6, "25 over the second block: {}, not {}", over.0.1, start + 120.0);
    let words = over.1.expect("posts");
    assert_eq!(words.trim_end_matches('.'), format!("G00 G43 H01 Z{}", over.0.1));
}

/// The second block straight over the first one: the probe can not go down through
/// it. The clearance stays, and the post refuses the first rapid.
#[test]
fn a_second_block_straight_over_the_touch_does_not_raise_the_probe() {
    let (world, mut h) = a_second_block(None);
    let alone = path_of(&world, &mut h).expect("the probe");
    let refused = [1.0, -1.0].map(|y| {
        let (world, mut h) = a_second_block(Some([0.0, y]));
        assert_eq!(path_of(&world, &mut h), Ok(alone), "along {y}");
        post_of(&world).err()
    });
    let why: Vec<&String> = refused.iter().flatten().collect();
    assert!(matches!(why[..], [w] if w.contains("ProbeWCS1: the first rapid")), "{refused:?}");
}
