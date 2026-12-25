//! #8944: a setup with no stock judges fixtures under the box of the parts of
//! the setup; a setup with no stock and no part names the fixtures that it
//! could not judge and holds the post.
//! Provenance: the job of #8329 without `SetStock` and an explicit-hole drill
//! job with no stock and no part; no vendor material consulted.

use camcraft_app::commands::DeleteEntity;
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::fixture_stack::{stack_problems, unjudged};
use camcraft_app::geo2d::Point2;
use camcraft_app::{model, setup_align};

use super::*;

/// The job of #8329 without `SetStock`: part 60 x 48 x 12 and a contour to `bottom`.
fn part_without_stock(bottom: f64) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(0.0, 0.0, 0.0), Point3::new(60.0, 48.0, 12.0))));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    h.execute(&world, CreateOperation::new(&world, "Op", TOOL, SrcRef::Entity("part".into()), contour(bottom)).expect("op"));
    h.execute(&world, GenerateOperation::new(&world, "Op").expect("generates"));
    assert!(model::stock_world_aabb_for(&world, None).is_none(), "no stock");
    (world, h)
}

/// An explicit-hole drill operation in a setup with no stock and no 3D part.
fn drill_without_stock_or_part() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("drill");
    h.execute(&world, AddTool::new(&world, "DR-0600", tool).expect("tool"));
    let params = OpParams::Drill {
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        top_z: Height::fixed(12.0),
        bottom_z: None,
        cycle: CycleChoice::Auto,
        peck: 0.0,
        dwell: 0.0,
        feed: 300.0,
        plunge_feed: 100.0,
        holes: vec![Hole {
            xy: Point2::new(30.0, 24.0),
            radius: 3.0,
            entry_z: 12.0,
            floor_z: 0.0,
            through: false,
            stepped: false,
        }],
        cross: vec![],
        break_through: None,
        break_through_from: Default::default(),
        picks: Default::default(),
        deep_peck: None,
    };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 48.0, dz: 12.0 }, Location::default()).expect("stock"));
    h.execute(&world, CreateOperation::new(&world, "Drill", "DR-0600", SrcRef::Stock, params).expect("op"));
    h.execute(&world, GenerateOperation::new(&world, "Drill").expect("generates"));
    h.execute(&world, DeleteEntity::new(&world, "Stock").expect("remove stock"));
    assert!(model::stock_world_aabb_for(&world, None).is_none(), "no stock");
    assert!(setup_align::part_aabb_in(&world, None).is_none(), "no part");
    (world, h)
}

/// #8944 table row 1: no stock, plate top at -3.000 (right height) - the
/// fixture collision check blocks the cut into the plate, with no false gap.
#[test]
fn without_stock_a_cut_into_the_plate_at_its_right_height_is_struck() {
    let (world, mut h) = part_without_stock(-4.0);
    block(&world, &mut h);
    plate_at(&world, &mut h, -3.0);
    let problems = posting::verification_gate(&world);
    assert!(problems.iter().any(|p| p.contains("strikes a fixture") && p.contains(PLATE)), "{problems:?}");
    assert_eq!(held(&world), Vec::<String>::new(), "the block stands on the plate");
}

/// #8944 table row 2: no stock, plate top at -5.000 (2 mm low) - the fixture
/// gap check judges under the part box and holds the post by name.
#[test]
fn without_stock_a_plate_modelled_too_low_holds_the_post_under_the_part_box() {
    let (world, mut h) = part_without_stock(-4.0);
    block(&world, &mut h);
    plate_at(&world, &mut h, -5.0);
    let problems = posting::verification_gate(&world);
    assert!(
        problems.iter().any(|p| p.starts_with("fixture '1-2-3 block'") && p.contains(PLATE) && p.contains("2.000 mm")),
        "the block hangs 2 mm over the plate and nothing holds the post: {problems:?}"
    );
}

/// #8944: with no stock and no part, a setup with no fixtures is not held;
/// once fixtures are present, the check names them and says it could not judge
/// them.
#[test]
fn without_stock_and_without_part_fixtures_are_named_not_judged() {
    let (world, mut h) = drill_without_stock_or_part();
    assert_eq!(unjudged(&world), Vec::new(), "no fixtures on the setup");
    assert_eq!(stack_problems(&world), Vec::<String>::new(), "no fixtures on the setup");

    plate_at(&world, &mut h, -5.0);
    let single = stack_problems(&world);
    assert!(
        single.len() == 1
            && single[0].contains(&format!("fixture '{PLATE}'"))
            && single[0].contains("could not be judged")
            && single[0].contains("no stock and no part"),
        "single fixture must be named: {single:?}"
    );

    block(&world, &mut h);
    let problems = posting::verification_gate(&world);
    assert!(
        problems.iter().any(|p| p.contains("1-2-3 block")
            && p.contains(PLATE)
            && p.contains("could not be judged")
            && p.contains("no stock and no part")),
        "both fixtures must be named by the gate: {problems:?}"
    );
    assert_eq!(unjudged(&world).len(), 1);
}
