//! Imported (plain mesh) fixtures against mod vise jaws (#10399).
//! Provenance: our own geometry over `block_in_mod_vise.rs`; exact tests from #10399.

use camcraft_app::accessory::mesh::cuboid;
use camcraft_app::commands::{ImportFixture, ImportModel};
use camcraft_app::geometry::{Mesh, Triangle};

use super::*;

fn box_tris(lo: [f64; 3], hi: [f64; 3]) -> Vec<Triangle> {
    cuboid(Point3::new(lo[0], lo[1], lo[2]), Point3::new(hi[0], hi[1], hi[2]))
}

fn import_fixture(j: &mut Job, name: &str, tris: Vec<Triangle>) -> String {
    let model = ImportModel::from_mesh(name, Mesh::from_facets(tris));
    let cmd = ImportFixture::new(&j.world, model, j.setup).expect("import fixture");
    let got = cmd.name().to_owned();
    j.h.execute(&j.world, cmd);
    got
}

#[test]
fn imported_box_in_fixed_jaw_holds_with_distance() {
    let mut j = plain();
    // 60 x 25 x 20 box centered at X = 60 (beside stock), Y = -25.5 (8 mm in fixed jaw face at Y = -30).
    let tris = box_tris([30.0, -38.0, 0.0], [90.0, -13.0, 20.0]);
    let fix = import_fixture(&mut j, "ClampBlock", tris);
    let jaw = j.fixed.clone();
    j.held("imported box 8 mm in fixed jaw", &fix, &jaw, "8.000 mm");
}

#[test]
fn imported_box_in_moving_jaw_turned_and_in_inches_holds() {
    // Moving jaw face is at Y = +30. 60 x 25 x 20 box turned 30 deg about Z, centered near (60, 25.5, 0)
    // so a corner enters the moving jaw.
    let mut j = plain();
    let rot = turned(30.0);
    let raw = box_tris([-30.0, -12.5, 0.0], [30.0, 12.5, 20.0]);
    let tris: Vec<Triangle> = raw
        .into_iter()
        .map(|t| {
            let p = |q: Point3| camcraft_app::geometry::transform_point(q, Point3::new(60.0, 25.5, 0.0), rot);
            Triangle::new(p(t.a), p(t.b), p(t.c))
        })
        .collect();
    let fix = import_fixture(&mut j, "TurnedClamp", tris);
    let holds = j.holds();
    assert_eq!(holds.len(), 1, "turned in moving jaw: {holds:?}");
    let said = holds[0].text();
    assert!(said.contains(&fix) && said.contains(&j.moving) && said.contains("mm"), "{said}");
    assert!(j.post("Face1", "EM-0600-4FL", face(TALL - 1.0)).is_err());

    // Inch-sized equivalent: 2.3622 x 0.9843 x 0.7874 in converted to mm, 8 mm in moving jaw.
    let mut j = plain();
    let (w, d, h) = (2.3622047244 * 25.4, 0.9842519685 * 25.4, 0.7874015748 * 25.4);
    let tris = box_tris([30.0, 30.0 - (d - 8.0), 0.0], [30.0 + w, 30.0 + 8.0, h]);
    let fix = import_fixture(&mut j, "InchClamp", tris);
    let jaw = j.moving.clone();
    j.held("inch box 8 mm in moving jaw", &fix, &jaw, "8.000 mm");
}

#[test]
fn imported_box_against_jaw_face_posts() {
    let mut j = plain();
    // Touches fixed jaw face at Y = -30 (0 mm in).
    let tris = box_tris([30.0, -30.0, 0.0], [90.0, -5.0, 20.0]);
    import_fixture(&mut j, "TouchBlock", tris);
    j.posts("touching fixed jaw face");
}

#[test]
fn l_shaped_fixture_over_jaw_top_posts() {
    let mut j = plain();
    // Foot stands beside the fixed jaw (Y = -20..0, Z = 0..50); arm reaches over its top (Y = -50..-20, Z = 42..50).
    // Fixed jaw body top is Z = 38.1, insert top is Z = 31.75; AABBs meet, real steel does not.
    // Placed at X = 40..100 so it is clear of the Face1 cutter passes over the stock.
    let (x0, x1) = (40.0, 100.0);
    let profile = [(-20.0, 0.0), (0.0, 0.0), (0.0, 50.0), (-50.0, 50.0), (-50.0, 42.0), (-20.0, 42.0)];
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
    import_fixture(&mut j, "LClamp", tris);
    j.posts("L-shape arm over jaw top");
}

#[test]
fn open_mesh_in_jaw_reports_visible_finding() {
    let mut j = plain();
    let mut tris = box_tris([30.0, -38.0, 0.0], [90.0, -13.0, 20.0]);
    tris.pop(); // Leave a hole so it is not a closed solid.
    let fix = import_fixture(&mut j, "OpenClamp", tris);
    let holds = j.holds();
    assert_eq!(holds.len(), 1, "open mesh in jaw: {holds:?}");
    let said = holds[0].text();
    assert!(said.contains(&fix) && said.contains(&j.fixed) && said.contains("closed solid"), "{said}");
    assert!(j.post("Face1", "EM-0600-4FL", face(TALL - 1.0)).is_err());
}
