//! #9743: jaws that touch a stock on two edges only hold nothing. The seat check says so
//! wherever the state comes from, and no command seats the stock that way. The contact
//! decides, not the angle: a round and a hexagon bar are held at each angle that gives
//! them their lines and flats.
//! Provenance: our own fixtures; the block is that of the issue, 100 x 60 x 50, as a model.

use super::own_stock::{Job, VISE, held_by, hold, holds, own, stock};
use super::*;

use camcraft_app::commands::{MoveFixture, SetStockSourceOnly};
use camcraft_app::geometry::quat_from_axis_angle;

/// The block, seen from above. A stock from a model turns with its part. One of the shape
/// Box does not: it stays square and becomes larger round the part (#561).
pub(super) const BLOCK: [(f64, f64); 4] = [(-50.0, -30.0), (50.0, -30.0), (50.0, 30.0), (-50.0, 30.0)];
pub(super) const EDGES: &str = "so it can turn between them";

pub(super) fn turn(j: &mut Job, deg: f64) {
    j.1.execute(&j.0, AlignPartToSetup::turn_by(&j.0, "Setup1", [0.0, 0.0, deg], TurnPivot::PartCentre).expect("turn"));
}

pub(super) fn top(j: &mut Job, z: f64) {
    op(&j.0, &mut j.1, "Top", SrcRef::Stock, face(z));
}

/// The vise closed by hand on a block of 100 x 60 that is turned by `deg` about Z 0.
pub(super) fn close_by_hand(j: &mut Job, deg: f64) {
    let (s, c) = deg.to_radians().sin_cos();
    let wide = 100.0 * s + 60.0 * c;
    let p = fixture::def_of(&j.0, &model::find_by_name(&j.0, VISE).expect("vise")).and_then(|d| d.vise).expect("vise");
    j.1.execute(&j.0, SetVise::new(&j.0, VISE, p.with_opening(wide)).expect("opening"));
    let z = pose(&j.0, VISE).z;
    j.1.execute(&j.0, MoveFixture::new(&j.0, VISE, at(0.0, 0.5 * wide, z)).expect("move"));
}

pub(super) fn posts(j: &Job) -> String {
    let gate = posting::verification_gate(&j.0);
    assert!(gate.is_empty(), "{gate:?}");
    posting::post_setup_unwritten(&j.0).map(|p| format!("{p:?}")).expect("posts")
}

pub(super) fn refused(j: &Job) {
    let why = SeatFixture::new(&j.0, VISE).err().expect("refused").to_string();
    assert!(why.contains(EDGES) || why.contains("turn the part or the vise until the jaws lie on a flat face"), "{why}");
}

/// The sides of a regular bar with `n` flats, `wide` over its corners, its first corner
/// at `deg`.
pub(super) fn regular(n: usize, wide: f64, deg: f64) -> Vec<(f64, f64)> {
    (0..n)
        .map(|k| {
            let (s, c) = (deg.to_radians() + std::f64::consts::TAU * k as f64 / n as f64).sin_cos();
            (0.5 * wide * c, 0.5 * wide * s)
        })
        .collect()
}

pub(super) fn turned(outline: &[(f64, f64)], deg: f64) -> Vec<(f64, f64)> {
    let (s, c) = deg.to_radians().sin_cos();
    outline.iter().map(|(x, y)| (x * c - y * s, x * s + y * c)).collect()
}

/// A closed upright bar 50 mm high on a convex outline.
pub(super) fn bar(outline: &[(f64, f64)]) -> Mesh {
    bar_of(outline, 50.0)
}

pub(super) fn bar_of(outline: &[(f64, f64)], high: f64) -> Mesh {
    let p = |k: usize, z: f64| Point3::new(outline[k % outline.len()].0, outline[k % outline.len()].1, z);
    let n = outline.len();
    let sides = (0..n).flat_map(|k| [Triangle::new(p(k, 0.0), p(k + 1, 0.0), p(k + 1, high)), Triangle::new(p(k, 0.0), p(k + 1, high), p(k, high))]);
    let ends = (1..n - 1).flat_map(|k| [Triangle::new(p(0, 0.0), p(k + 1, 0.0), p(k, 0.0)), Triangle::new(p(0, high), p(k, high), p(k + 1, high))]);
    Mesh::from_facets(sides.chain(ends).collect())
}

/// [`mesh_in_a_vise`] of any closed body.
pub(super) fn body_in_a_vise(mesh: Mesh) -> Job {
    let mut j = own(true);
    j.1.execute(&j.0, ImportModel::from_mesh("billet", mesh));
    stock(&mut j, StockShape::FromModel { source: "billet".into() }, 0.0);
    j.1.execute(&j.0, SetStockSourceOnly::new(&j.0, true).expect("raw stock"));
    hold(&mut j, false);
    j
}

/// A stock from a mesh, in a vise that was fitted to it.
pub(super) fn from_mesh(outline: &[(f64, f64)]) -> Job {
    mesh_in_a_vise(outline, false)
}

pub(super) fn mesh_in_a_vise(outline: &[(f64, f64)], bars: bool) -> Job {
    let mut j = body_in_a_vise(bar(outline));
    if bars {
        let pair = Accessory::default_of("parallels").expect("parallels");
        let to = AccessoryPlacement::UnderStockInVise { vise: VISE.into(), above: 20.0 };
        j.1.execute(&j.0, InsertAccessory::new(&j.0, &pair, None, to).expect("parallels"));
    }
    j
}

#[test]
fn a_block_that_is_not_square_to_the_jaws_is_not_seated_on_two_edges() {
    for bars in [false, true] {
        for deg in [37.0, 5.0, 0.5, 0.2, 0.13] {
            let mut j = mesh_in_a_vise(&BLOCK, bars);
            turn(&mut j, deg);
            top(&mut j, 49.0);
            assert!(holds(&j.0).iter().any(|t| t.contains(EDGES)), "{deg}: {:?}", holds(&j.0));
            refused(&j);
            assert!(posting::post_setup_unwritten(&j.0).is_err(), "{deg}");
        }
    }
}

#[test]
fn jaws_closed_by_hand_on_two_edges_hold_the_post_also_from_a_file() {
    for deg in [37.0, 5.0, 0.5, 0.2, 0.13] {
        let mut j = from_mesh(&BLOCK);
        turn(&mut j, deg);
        close_by_hand(&mut j, deg);
        top(&mut j, 49.0);
        held_by(&j, EDGES);
        refused(&j);
        let again = new_world();
        project::open(&again, &project::save_text(&j.0).expect("save")).expect("load");
        assert_eq!(holds(&again), holds(&j.0), "{deg}");
    }
}

#[test]
fn a_block_that_is_square_to_the_jaws_is_seated_and_posts() {
    for (deg, open) in [(90.0, 100.0), (180.0, 60.0), (270.0, 100.0)] {
        let mut j = from_mesh(&BLOCK);
        turn(&mut j, deg);
        if !holds(&j.0).is_empty() {
            j.1.execute(&j.0, SeatFixture::new(&j.0, VISE).expect("seats"));
        }
        assert!(near(opening(&j.0, VISE), open), "{deg}: {}", opening(&j.0, VISE));
        assert!(seat_check::findings(&j.0).is_empty(), "{deg}: {:?}", seat_check::findings(&j.0));
        top(&mut j, 49.0);
        posts(&j);
    }
}

/// The closing jaws turn the block by so little until it stands between them.
#[test]
fn a_block_that_the_jaws_turn_square_by_a_tenth_of_a_degree_posts() {
    for (deg, way) in [(0.11, 1.0), (0.11, -1.0), (0.05, 1.0), (0.02, 1.0)] {
        let mut j = from_mesh(&turned(&BLOCK, way * deg));
        assert!(seat_check::findings(&j.0).is_empty(), "{deg}: {:?}", seat_check::findings(&j.0));
        top(&mut j, 49.0);
        posts(&j);
    }
    let all = holds(&from_mesh(&turned(&BLOCK, -0.13)).0);
    assert!(all.len() == 1 && all[0].contains("so it can turn between them (0.13 degrees counterclockwise to a flat face, seen from above)"), "{all:?}");
}

/// A stock of the shape Box stays square to the setup when its part turns, so the jaws
/// have its flat faces. The document says so, and so does the program over its full size.
#[test]
fn a_box_that_stays_square_round_a_turned_part_is_seated() {
    let mut j = own(true);
    stock(&mut j, StockShape::Box { dx: 100.0, dy: 60.0, dz: 50.0 }, 0.0);
    hold(&mut j, false);
    turn(&mut j, 37.0);
    let e = camcraft_app::setup::stock_entity(&j.0, Some("Setup1")).expect("stock");
    let Some(StockShape::Box { dx, dy, .. }) = model::stock_def_of(&j.0, &e) else { panic!("a box") };
    assert!((dx - 115.972).abs() < 1e-3 && (dy - 108.100).abs() < 1e-3, "{dx} {dy}");
    assert_eq!(model::transform_of(&j.0, &e).unwrap_or_default().rot, Location::default().rot);
    j.1.execute(&j.0, SeatFixture::new(&j.0, VISE).expect("seats"));
    assert!(seat_check::findings(&j.0).is_empty(), "{:?}", seat_check::findings(&j.0));
    top(&mut j, 49.0);
    assert!(posts(&j).contains("G01 X62.986 Y-49.05 Z49."), "it faces the larger block");
}

#[test]
fn a_bar_with_flats_is_held_on_the_flats_and_not_on_the_corners() {
    // A corner at 0 degrees has a flat along the jaws at each 60 (45, 90) degrees.
    for (n, flat, corner) in [(6, 0.0, 30.0), (8, 22.5, 0.0), (4, 45.0, 0.0)] {
        for k in 0..n {
            let step = 360.0 / n as f64 * k as f64;
            let j = from_mesh(&regular(n, 60.0, flat + step));
            assert!(seat_check::findings(&j.0).is_empty(), "{n} flats at {step}: {:?}", seat_check::findings(&j.0));
            let j = from_mesh(&regular(n, 60.0, corner + step));
            assert!(holds(&j.0).len() == 1 && holds(&j.0)[0].contains(EDGES), "{n} corners at {step}: {:?}", holds(&j.0));
        }
    }
}

#[test]
fn a_mesh_stock_is_judged_by_its_contact() {
    // A flat face against one jaw and a point against the other: a turn opens the jaws.
    let wedge = [(-40.0, -30.0), (40.0, -30.0), (10.0, 30.0)];
    // Flats that lie past each other: a turn closes them.
    let skew = [(-50.0, -30.0), (-10.0, -30.0), (50.0, 30.0), (10.0, 30.0)];
    // Two flats of 5 mm, 60 mm apart.
    let plate = [(-2.5, -30.0), (2.5, -30.0), (2.5, 30.0), (-2.5, 30.0)];
    for (name, outline, deg, held) in [
        ("block", &BLOCK[..], 0.0, true),
        ("block", &BLOCK, 90.0, true),
        ("block", &BLOCK, 37.0, false),
        ("block", &BLOCK, 0.5, false),
        ("wedge", &wedge, 0.0, true),
        ("wedge", &wedge, 10.0, false),
        ("skew", &skew, 0.0, false),
        ("plate", &plate, 0.0, true),
        ("plate", &plate, 2.9, false),
        ("plate", &plate, 20.0, false),
    ] {
        let j = from_mesh(&turned(outline, deg));
        let all = holds(&j.0);
        assert_eq!(all.is_empty(), held, "{name} at {deg}: {all:?}");
        assert!(held || all[0].contains(EDGES), "{name} at {deg}: {all:?}");
    }
}

/// The vise of 12 mm jaws in Setup2, turned by `deg` and closed on a block of `x` by `y`.
pub(super) fn vise_at(world: &World, h: &mut History, deg: f64, (x, y): (f64, f64)) -> String {
    let (s, c) = deg.to_radians().sin_cos();
    let wide = x * s + y * c;
    // The stock is turned by -`deg` in the frame of the vise.
    let to = Location { rot: quat_from_axis_angle(2, deg.to_radians()), ..at(-0.5 * wide * s, 0.5 * wide * c, 0.0) };
    let cmd = InsertVise::new(world, &low_vise(12.0).with_opening(wide), Some("Setup2"), VisePlacement::At(to)).expect("vise");
    let name = cmd.name().to_owned();
    h.execute(world, cmd);
    name
}

#[test]
fn a_stock_that_a_setup_takes_over_is_judged_by_its_contact() {
    for (sides, size) in [(false, (64.0, 53.72)), (true, (60.0, 48.0))] {
        for (deg, held) in [(0.0, true), (90.0, true), (37.0, false), (5.0, false), (0.5, false)] {
            let (world, mut h) = job(sides, Some(AlignPreset::FlipX));
            let name = vise_at(&world, &mut h, deg, size);
            let all: Vec<_> = seat_check::findings(&world).iter().map(seat_check::Finding::text).collect();
            assert_eq!(all.is_empty(), held, "sides {sides}, {deg}: {all:?}");
            assert!(held || all[0].contains(EDGES), "sides {sides}, {deg}: {all:?}");
            assert!(SeatFixture::new(&world, &name).is_err());
        }
    }
}

/// A cut stock that is turned by 37 degrees is known to a grid cell only. The user can
/// confirm a seat there by eye, but not one on two edges.
#[test]
fn a_look_at_the_machine_does_not_answer_two_edges() {
    let (world, mut h) = job(true, Some(AlignPreset::FlipX));
    h.execute(&world, AlignPartToSetup::turn_by(&world, "Setup2", [0.0, 0.0, 37.0], TurnPivot::PartCentre).expect("turn"));
    let (s, c) = 37.0_f64.to_radians().sin_cos();
    let wide = 60.0 * s + 48.0 * c;
    let cmd = InsertVise::new(&world, &low_vise(12.0).with_opening(wide), Some("Setup2"), VisePlacement::At(at(0.0, 0.5 * wide, 0.0))).expect("vise");
    let name = cmd.name().to_owned();
    h.execute(&world, cmd);
    let all = seat_check::findings(&world);
    assert!(all.iter().any(|f| f.level == Level::Hold && f.text().contains(EDGES)), "{all:?}");
    assert!(camcraft_app::commands::ConfirmHang::new(&world, &name).is_err());
}

/// A vise beside the stock that a setup takes over: the seat would bring it there.
#[test]
fn a_vise_beside_a_turned_block_is_not_brought_to_its_edges() {
    for (deg, held) in [(0.0, false), (37.0, true)] {
        let (world, mut h) = bare(None, None, RAW);
        activate(&world, &mut h, "Setup1");
        h.execute(&world, ImportModel::from_mesh("billet", bar(&turned(&BLOCK, deg))));
        h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "billet".into() }, Location::default()).expect("stock"));
        h.execute(&world, SetStockSourceOnly::new(&world, true).expect("raw stock"));
        h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipX).expect("over"));
        activate(&world, &mut h, "Setup2");
        let low = held_stock::rough(&world, Some("Setup2")).expect("known").expect("taken over").whole().expect("box").min.z;
        let cmd = InsertVise::new(&world, &low_vise(12.0).with_opening(60.0), Some("Setup2"), VisePlacement::At(at(400.0, 0.0, low))).expect("vise");
        let name = cmd.name().to_owned();
        h.execute(&world, cmd);
        let got = SeatFixture::new(&world, &name).map(|_| ()).map_err(|e| e.to_string());
        assert_eq!(got.is_err(), held, "{deg}: {got:?}");
        assert!(got.err().is_none_or(|why| why.contains(EDGES)));
    }
}

/// The word that the part hangs covers a gap under it, never a part that can turn.
#[test]
fn a_part_that_hangs_on_two_edges_is_not_confirmed() {
    let mut j = from_mesh(&BLOCK);
    turn(&mut j, 37.0);
    close_by_hand(&mut j, 37.0);
    let to = pose(&j.0, VISE);
    j.1.execute(&j.0, MoveFixture::new(&j.0, VISE, Location { pos: Point3::new(to.x, to.y, to.z - 4.0), ..Default::default() }).expect("down"));
    top(&mut j, 49.0);
    held_by(&j, EDGES);
    assert!(camcraft_app::commands::ConfirmHang::new(&j.0, VISE).is_err());
}

/// The steps of the issue through MCP, to the posted text.
#[test]
fn mcp_seat_fixture_refuses_the_turned_block_and_the_post_stays_held() {
    for (deg, held) in [(37.0, true), (5.0, true), (0.5, true), (90.0, false)] {
        let mut j = from_mesh(&BLOCK);
        top(&mut j, 49.0);
        let dir = std::env::temp_dir().join(format!("camcraft-corner-{}-{deg}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        let file = dir.join("block.camproj");
        std::fs::write(&file, project::save_text(&j.0).expect("save")).expect("write");
        let mut server = camcraft_app::mcp::Server::new();
        let mut call = |tool: &str, args: serde_json::Value| {
            let msg = serde_json::json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": tool, "arguments": args } });
            let got = server.handle(&msg).expect("a reply")["result"].clone();
            (got["isError"] == serde_json::json!(true), got.to_string())
        };
        assert!(!call("open_project", serde_json::json!({ "path": file })).0);
        assert!(!call("turn_part", serde_json::json!({ "deg": [0, 0, deg], "pivot": "part_centre" })).0);
        assert!(!call("generate", serde_json::json!({})).0);
        let nc = dir.join("block.nc");
        let (kept, said) = call("post", serde_json::json!({ "output": nc }));
        assert!(kept && !nc.exists(), "the turn alone holds: {said}");
        let (kept, said) = call("seat_fixture", serde_json::json!({ "name": VISE }));
        assert_eq!(kept, held, "{deg}: {said}");
        let _ = call("generate", serde_json::json!({}));
        let (kept, said) = call("post", serde_json::json!({ "output": nc }));
        assert_eq!((kept, nc.exists()), (held, !held), "{deg}: {said}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
