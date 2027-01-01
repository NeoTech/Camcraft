//! A fixture whose drawn (imported) shape stands in the screw housing of a built-in vise while
//! its sizes are clear of it holds the post with the real depth (#10324).
//! Provenance: our own fixtures over `block_in_the_screw_housing.rs` and the example in #10324.

use camcraft_app::accessory::jaw::JawSpec;
use camcraft_app::accessory::mesh::cuboid;
use camcraft_app::commands::UpdateModel;
use camcraft_app::geometry::{Mesh, Triangle};

use super::*;

fn box_tris(lo: [f64; 3], hi: [f64; 3]) -> Vec<Triangle> {
    cuboid(Point3::new(lo[0], lo[1], lo[2]), Point3::new(hi[0], hi[1], hi[2]))
}

/// Put a 20 mm block on the floor behind the screw housing of a "6 in" vise, then replace its
/// mesh so the real shape reaches `into` mm into the housing while its old sizes stay clear.
fn imported_behind_housing(size: &str, tilt_deg: f64, into: f64) -> (Job, String) {
    let mut j = job(size, 0.0);
    if tilt_deg != 0.0 {
        let rot = quat_from_axis_angle(0, tilt_deg.to_radians());
        let at = Location { pos: quat_rotate_point(rot, Point3::new(0.0, HALF, -UNDER)), rot };
        let cmd = InsertVise::new(&j.world, &j.p, None, VisePlacement::At(at)).expect("tilted vise");
        j.h.execute(&j.world, camcraft_app::commands::DeleteEntity::new(&j.world, &j.vise).expect("del"));
        j.vise = cmd.name().to_owned();
        j.h.execute(&j.world, cmd);
    }
    let (back, _, _) = j.housing();
    let rot = quat_from_axis_angle(0, tilt_deg.to_radians());
    let frame = Location { pos: quat_rotate_point(rot, Point3::new(0.0, HALF, -UNDER)), rot };
    let q = quat_rotate_point(frame.rot, Point3::new(0.0, back + 10.0, 0.0));
    let at = Location { pos: Point3::new(q.x + frame.pos.x, q.y + frame.pos.y, q.z + frame.pos.z), rot: frame.rot };
    let name = j.block([20.0, 20.0, 20.0], at);
    assert!(j.found().iter().all(|f| !f.what.contains("screw housing")), "old sizes must be clear of housing: {:?}", j.found());
    // In block's own frame, back face toward housing is y = -10.0; extend to -10.0 - into.
    let shape = box_tris([-10.0, -10.0 - into, 0.0], [10.0, 10.0, 20.0]);
    j.h.execute(&j.world, UpdateModel::new(&j.world, &name, Mesh::from_facets(shape)).expect("update"));
    (j, name)
}

#[test]
fn imported_block_in_screw_housing_is_held_with_real_depth() {
    let (mut j, name) = imported_behind_housing("6 in", 0.0, 5.0);
    let hold = j.in_the_housing(&name, 5.0, "6 in vise, imported block 5 mm in housing");
    assert_eq!(hold.refusal.as_deref(), Some("take the block out of the screw housing of the vise"));
    let why = j.hole().expect_err("must refuse post");
    assert!(why.contains(&name) && why.contains("5.000 mm") && why.contains("screw housing"), "{why}");
}

#[test]
fn imported_block_touching_or_clear_of_housing_posts() {
    for (label, into) in [("touch", 0.0), ("film", 0.01), ("clear", -1.0)] {
        let (mut j, _) = imported_behind_housing("6 in", 0.0, into);
        j.clear(label);
        j.posts(label);
    }
}

#[test]
fn imported_parallels_and_soft_jaw_in_housing_are_held() {
    // Parallels behind housing with real shape 5 mm in housing.
    let mut j = job("6 in", 0.0);
    let (back, _, _) = j.housing();
    let frame = Location { pos: Point3::new(0.0, HALF, -UNDER), ..Default::default() };
    let pair = Accessory::Parallels { height: 12.0, thickness: 6.0, length: 40.0, spacing: 20.0 };
    let at = Location { pos: Point3::new(0.0, frame.pos.y + back + 20.0, frame.pos.z), ..Default::default() };
    let cmd = InsertAccessory::new(&j.world, &pair, None, AccessoryPlacement::At(at)).expect("parallels");
    let pname = cmd.name().to_owned();
    j.h.execute(&j.world, cmd);
    let shape = box_tris([-20.0, -25.0, 0.0], [20.0, 16.0, 12.0]);
    j.h.execute(&j.world, UpdateModel::new(&j.world, &pname, Mesh::from_facets(shape)).expect("update"));
    let holds = j.found();
    assert!(holds.len() == 1 && holds[0].level == Level::Hold && holds[0].what.contains("5.000 mm in the screw housing"), "{holds:?}");
    assert!(j.hole().is_err());

    // Soft jaw behind housing with real shape 5 mm in housing.
    let mut j = job("6 in", 0.0);
    let (back, _, _) = j.housing();
    let jaw = Accessory::SoftJaw { width: 125.0, height: 20.0, thickness: 20.0, spec: JawSpec::default() };
    let at = Location { pos: Point3::new(0.0, HALF + back + 10.0, -UNDER), ..Default::default() };
    let cmd = InsertAccessory::new(&j.world, &jaw, None, AccessoryPlacement::At(at)).expect("soft jaw");
    let jname = cmd.name().to_owned();
    j.h.execute(&j.world, cmd);
    let shape = box_tris([-62.5, -15.0, 0.0], [62.5, 20.0, 20.0]);
    j.h.execute(&j.world, UpdateModel::new(&j.world, &jname, Mesh::from_facets(shape)).expect("update"));
    let holds = j.found();
    assert!(holds.len() == 1 && holds[0].level == Level::Hold && holds[0].what.contains("5.000 mm in the screw housing"), "{holds:?}");
    assert!(j.hole().is_err());
}

#[test]
fn imported_block_in_tilted_vise_housing_and_non_box_shape_are_held() {
    // Tilted 15 deg about X (the tilted vise itself has a seat finding, merged with the housing hold).
    let (j, name) = imported_behind_housing("6 in", 15.0, 5.0);
    let holds = j.found();
    assert!(holds.iter().any(|f| f.level == Level::Hold && f.what.contains(&name) && f.what.contains("5.000 mm in the screw housing")), "{holds:?}");

    // Non-box (L-shaped prism) whose foot is clear behind housing and lower lip sticks 5 mm into housing.
    let mut j = job("6 in", 0.0);
    let (back, _, _) = j.housing();
    let at = Location { pos: Point3::new(0.0, HALF + back + 10.0, -UNDER), ..Default::default() };
    let name = j.block([20.0, 20.0, 20.0], at);
    // Profile in (y, z) extruded X in [-10, 10]: back at y=10, lower lip reaches y=-15 (5 mm in housing).
    let (x0, x1) = (-10.0, 10.0);
    let profile = [(-15.0, 0.0), (10.0, 0.0), (10.0, 20.0), (-5.0, 20.0), (-5.0, 8.0), (-15.0, 8.0)];
    let p = |x: f64, (y, z): (f64, f64)| Point3::new(x, y, z);
    let mut tris = Vec::new();
    for k in 0..4 {
        let (a, b) = (profile[k], profile[k + 1]);
        tris.push(Triangle::new(p(x1, profile[5]), p(x1, a), p(x1, b)));
        tris.push(Triangle::new(p(x0, profile[5]), p(x0, b), p(x0, a)));
    }
    for i in 0..profile.len() {
        let (a, b) = (profile[i], profile[(i + 1) % profile.len()]);
        tris.push(Triangle::new(p(x0, a), p(x0, b), p(x1, b)));
        tris.push(Triangle::new(p(x0, a), p(x1, b), p(x1, a)));
    }
    j.h.execute(&j.world, UpdateModel::new(&j.world, &name, Mesh::from_facets(tris)).expect("update"));
    j.in_the_housing(&name, 5.0, "non-box L-shape 5 mm in housing");
}
