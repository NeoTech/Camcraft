//! Pin compact JSON + gzip-compressed toolpath cache round trip (#5574).

use camcraft_app::cl::{Move, MoveKind, Toolpath as ClToolpath};
use camcraft_app::commands::{AddTool, CreateOperation, History, ImportModel};
use camcraft_app::geometry::{cube, Point3};
use camcraft_app::links::Links;
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::project;
use camcraft_app::schema::Toolpath;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

#[test]
fn large_cached_toolpath_compresses_and_round_trips() {
    let world = new_world();
    let mut h = History::default();
    let mesh = cube(Point3::ZERO, Point3::new(40.0, 40.0, 10.0));
    h.execute(&world, ImportModel::from_mesh("part", mesh));
    let tool = catalog()
        .into_iter()
        .find(|(n, _)| *n == "EM-0600-4FL")
        .map(|(_, t)| t)
        .expect("catalog");
    h.execute(&world, AddTool::new(&world, "T1", tool).expect("tool"));
    h.execute(
        &world,
        CreateOperation::new(
            &world,
            "Pocket1",
            "T1",
            SrcRef::Entity("part".into()),
            OpParams::Contour {
                tilt: None,
                stock_to_leave: 0.0,
                clearance_z: Height::fixed(10.0),
                retract_z: Height::fixed(8.0),
                top_z: Height::fixed(5.0),
                bottom_z: Height::fixed(0.0),
                stepdown: 2.5,
                feed: 800.0,
                plunge_feed: 200.0,
                climb: true,
                side: Side::Auto,
                lead: Lead::Perpendicular { length: 6.0 },
                tolerance: 0.01,
                tab_count: 0,
                tab_width: 0.0,
                tab_height: 0.0,
                entry: camcraft_app::machining3d::Entry3D::Plunge,
                helix_radius: 1.0,
                blend_turns: false,
                blend_radius: None,
                links: Links::PLANAR,
                chain_overrides: Vec::new(),
                finish: None,
                finish_feed: None,
                picks: Default::default(),
            },
        )
        .expect("op"),
    );

    let mut moves = Vec::with_capacity(6000);
    let mut prev = Point3::new(0.0, 0.0, 5.0);
    for i in 1..=6000 {
        let next = Point3::new((i % 100) as f64 * 0.25, (i / 100) as f64 * 0.25, -1.0);
        moves.push(Move::new(
            if i == 1 { MoveKind::Rapid } else { MoveKind::Feed },
            prev,
            next,
            if i == 1 { None } else { Some(600.0) },
        ));
        prev = next;
    }
    let path = ClToolpath::new(moves);

    let op_e = model::find_by_name(&world, "Pocket1").expect("op");
    op_e.entity_view(&world).set(Toolpath::new(path.clone(), vec![]));

    let saved = project::save_text(&world).expect("save_text");
    let v: serde_json::Value = serde_json::from_str(&saved).expect("valid json");
    let op_json = v["entities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["name"] == "Pocket1")
        .unwrap();
    assert!(op_json["operation"]["cache"].is_null(), "large cache moved to cache_gz");
    assert!(op_json["operation"]["cache_gz"].is_string(), "cache_gz present");
    assert!(saved.len() < 250_000, "expected compressed size < 250 KB, got {}", saved.len());

    let loaded = new_world();
    project::open(&loaded, &saved).expect("reload");
    let op_back = model::find_by_name(&loaded, "Pocket1").expect("op back");
    let tp_back = model::toolpath_of(&loaded, &op_back).expect("cached toolpath back");
    assert_eq!(tp_back.path.moves.len(), 6000);
    assert_eq!(tp_back.path.moves[0], path.moves[0]);
    assert_eq!(tp_back.path.moves[5999], path.moves[5999]);
}
