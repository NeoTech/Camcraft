//! Native command fixtures for the axial references in the turning view.
//! Provenance: CamCraft's own stock and accessory commands and a synthetic bar.

use super::*;
use camcraft_app::commands::{AccessoryPlacement, History, InsertAccessory, SetFixtureFixed, SetStock};
use camcraft_app::world::new_world;

fn at(x: f64, y: f64, z: f64) -> Location {
    Location { pos: Point3::new(x, y, z), ..Location::default() }
}

fn setup_with(shape: StockShape, stock_at: Location, chuck: &Accessory, placement: AccessoryPlacement) -> World {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, SetStock::new(&world, shape, stock_at).expect("stock"));
    let cmd = InsertAccessory::new(&world, chuck, None, placement).expect("chuck");
    history.execute(&world, cmd);
    world
}

fn bar() -> StockShape {
    StockShape::Cylinder { diameter: 40.0, height: 58.0 }
}

fn three() -> Accessory {
    let mut chuck = Accessory::default_of("three_jaw_chuck").expect("three jaws");
    for (name, value) in [
        ("body_diameter", 100.0),
        ("body_length", 36.0),
        ("bore_diameter", 32.0),
        ("jaw_length", 22.0),
        ("jaw_width", 15.0),
        ("jaw_height", 10.0),
    ] {
        chuck = chuck.with_dim(name, value).expect("native chuck dimension");
    }
    chuck
}

fn mounted() -> World {
    setup_with(bar(), at(0.0, 0.0, -28.0), &three(), AccessoryPlacement::OnStock)
}

#[test]
fn focus_on_a_mounted_stock_and_fixture_visibility_only_change_the_view() {
    use crate::view_frame::{self, ViewFrame};
    use crate::viewport::ProjectionMode;
    use camcraft_app::machine::Machine;
    let mut state = crate::state::State::new();
    assert!(!view_frame::frame_stock(&mut state));
    let world = &state.world;
    let mut history = History::default();
    let stock = SetStock::new(world, bar(), at(0., 0., -28.)).unwrap();
    history.execute(world, stock);
    let chuck = InsertAccessory::new(world, &three(), None, AccessoryPlacement::OnStock).unwrap();
    history.execute(world, chuck);
    let machine = Machine { model: "Mill-turn".into(), kind: Some("mill-turn".into()), ..Machine::default() };
    camcraft_app::testkit::machine(world, "focus.mch", Some(&machine));
    let jaw = fixture::tagged(world, None)[0].0.clone();
    let before = inspect(world).unwrap();
    state.sim = Some(crate::state::Sim::new());
    state.cam.projection = ProjectionMode::Orthographic;
    assert!(view_frame::frame_stock(&mut state));
    assert_eq!(state.cam.frame, ViewFrame::HorizontalMillTurn);
    assert_eq!(state.cam.projection, ProjectionMode::Orthographic);
    assert_eq!(state.cam.target, [0., 0., -4.]);
    assert!(!state.hidden_in_view(&jaw));
    state.inspect.hide_fixtures = true;
    assert!(state.hidden_in_view(&jaw));
    assert_eq!(inspect(&state.world), Some(before));
    assert!(!state.active_stock_hidden());
    state.sim = None;
    assert!(!state.hidden_in_view(&jaw));
    assert!(state.pending.is_empty());
}

#[test]
fn same_setup_skips_rebuild_until_the_bar_mesh_or_chuck_pose_changes() {
    let world = mounted();
    let mut cache = Cache::default();
    let fit = cache.get(&world).unwrap();
    assert_eq!(cache.get(&world), Some(fit));
    assert_eq!(cache.builds, 1);
    let chuck = fixture::tagged(&world, None)[0].1;
    let original = model::transform_of(&world, &chuck).unwrap();
    model::set_transform(&world, &chuck, at(1., 0., -28.));
    assert!(cache.get(&world).is_none());
    assert!(cache.get(&world).is_none());
    assert_eq!(cache.builds, 2);
    model::set_transform(&world, &chuck, original);
    assert_eq!(cache.get(&world), Some(fit));
    let bar = setup::stock_entity(&world, None).unwrap();
    let mut tris = model::facets_of(&world, &bar).unwrap().to_vec();
    tris[0].a.x += 0.02;
    model::set_facets(&world, &bar, tris.into());
    assert!(cache.get(&world).is_none());
    assert_eq!(cache.builds, 4);
}

#[test]
fn a_fitted_bar_shows_world_planes_and_the_length_beyond_the_jaws() {
    let read = inspect(&mounted()).expect("native fit");
    assert_eq!(read.center_xy, [0.0, 0.0]);
    assert_eq!(read.stock_od, 40.0);
    assert_eq!((read.stock_bottom_z, read.stock_front_z), (-28.0, 30.0));
    assert_eq!(read.jaws, 3);
    assert_eq!((read.chuck_face_z, read.jaw_front_z), (-28.0, -18.0));
    assert_eq!(read.projection, 48.0);
}

#[test]
fn four_jaws_and_a_translated_bar_share_the_same_axis() {
    let four = Accessory::default_of("four_jaw_chuck").expect("four jaws");
    let world = setup_with(bar(), at(4.0, -8.0, -10.0), &four, AccessoryPlacement::OnStock);
    let read = inspect(&world).expect("fitted four jaw");
    assert_eq!(read.jaws, 4);
    assert_eq!(read.center_xy, [4.0, -8.0]);
    assert_eq!(read.stock_front_z, 48.0);
}

#[test]
fn a_step_lifts_the_stock_but_the_jaw_front_is_measured_from_the_chuck_face() {
    let stepped = three().with_dim("step_height", 4.0).expect("height").with_dim("step_depth", 3.0).expect("depth");
    let world = setup_with(bar(), at(0.0, 0.0, -28.0), &stepped, AccessoryPlacement::OnStock);
    let read = inspect(&world).expect("stepped fit");
    assert_eq!((read.stock_bottom_z, read.chuck_face_z), (-28.0, -32.0));
    assert_eq!((read.jaw_front_z, read.projection), (-22.0, 52.0));
}

#[test]
fn a_collet_and_an_inside_grip_supply_no_outside_jaw_reference() {
    let collet = Accessory::default_of("collet_chuck").expect("collet");
    let inside = three().with_dim("jaw_length", 8.0).expect("short jaws").with_grip("inside").expect("grip");
    let at_face = at(0.0, 0.0, -28.0);
    for unsupported in [collet, inside] {
        let world = setup_with(bar(), at_face, &unsupported, AccessoryPlacement::At(at_face));
        assert!(inspect(&world).is_none());
    }
}

#[test]
fn missing_square_tilted_or_displaced_work_has_no_inferred_grip() {
    assert!(inspect(&new_world()).is_none());
    let square = StockShape::Box { dx: 40.0, dy: 40.0, dz: 58.0 };
    let world = setup_with(square, Location::default(), &three(), AccessoryPlacement::At(Location::default()));
    assert!(inspect(&world).is_none());
    let world = mounted();
    let stock = setup::stock_entity(&world, None).expect("stock");
    let pose = model::transform_of(&world, &stock).expect("stock pose");
    for bad in [
        at(0.1, 0.0, -28.0),
        at(0.0, 0.0, -27.9),
        Location { rot: [1., 0., 0., 0.], ..pose },
        Location { rot: [0., 0.1, 0., 1.], ..pose },
    ] {
        model::set_transform(&world, &stock, bad);
        assert!(inspect(&world).is_none());
    }
}

#[test]
fn two_chucks_or_a_grip_of_the_wrong_size_cannot_be_read_as_one_fit() {
    let world = mounted();
    let four = Accessory::default_of("four_jaw_chuck").expect("four jaws");
    let second = InsertAccessory::new(&world, &four, None, AccessoryPlacement::OnStock).expect("second chuck");
    History::default().execute(&world, second);
    assert!(inspect(&world).is_none());
    let wide = three().with_dim("grip_diameter", 42.0).expect("open jaws");
    let at_face = at(0.0, 0.0, -28.0);
    assert!(inspect(&setup_with(bar(), at_face, &wide, AccessoryPlacement::At(at_face))).is_none());
}

#[test]
fn a_fixed_or_tilted_chuck_is_not_a_spindle_reference() {
    let world = mounted();
    let (name, chuck) = fixture::tagged(&world, None).pop().expect("one fixture");
    let fixed = SetFixtureFixed::new(&world, &name, true).expect("fix fixture");
    History::default().execute(&world, fixed);
    assert!(inspect(&world).is_none());
    let released = SetFixtureFixed::new(&world, &name, false).expect("release fixture");
    History::default().execute(&world, released);
    assert!(inspect(&world).is_some());
    let pose = model::transform_of(&world, &chuck).expect("chuck pose");
    model::set_transform(&world, &chuck, Location { rot: [0.1, 0., 0., 1.], ..pose });
    assert!(inspect(&world).is_none());
}

#[test]
fn an_import_over_the_chuck_or_stock_invalidates_the_dimensions() {
    for replace_chuck in [true, false] {
        let world = mounted();
        let stock = setup::stock_entity(&world, None).expect("stock");
        let chuck = fixture::tagged(&world, None)[0].1;
        let entity = if replace_chuck { chuck } else { stock };
        let mut changed = model::facets_of(&world, &entity).expect("facets").to_vec();
        changed[0].a.x += 0.01;
        model::set_facets(&world, &entity, changed.into());
        assert!(inspect(&world).is_none());
    }
}
