//! When a soft jaw or a piece in it has an imported or repaired shape whose real boxes meet,
//! `seat_check_stray_jaw` reports `fixture_seat_not_checked` instead of dropping the pair
//! silently (#10417).
//! Provenance: our own fixtures over the reproduction in #10417.

use camcraft_app::accessory::mesh::cuboid;
use camcraft_app::accessory::nest::{Nest, NestShape};
use camcraft_app::commands::{ImportFixture, ImportModel, RepairModel, UpdateModel};
use camcraft_app::geometry::{Mesh, Triangle};

use super::*;

fn solid(lo: [f64; 3], hi: [f64; 3]) -> Vec<Triangle> {
    cuboid(Point3::new(lo[0], lo[1], lo[2]), Point3::new(hi[0], hi[1], hi[2]))
}

fn stray_jaw_job(nest: Option<Nest>) -> (Job, String) {
    let mut j = Job::new([130.0, 44.0, 15.0], spot(0.0, 0.0, 8.0, 0.0));
    j.block([40.0, 40.0, 8.0], Location::default());
    let model = ImportModel::from_mesh("Shop vise", Mesh::from_facets(solid([66.0, -100.0, -30.0], [191.0, 100.0, 0.0])));
    j.h.execute(&j.world, ImportFixture::new(&j.world, model, None).expect("import"));
    let jaw = Accessory::SoftJaw { width: 125.0, height: 20.0, thickness: 20.0, spec: JawSpec { nest, ..JawSpec::default() } };
    let jaw_name = j.insert(&jaw, spot(128.5, 22.0, 0.0, 0.0));
    (j, jaw_name)
}

#[test]
fn imported_shape_over_jaw_reports_unchecked_with_both_names() {
    let (mut j, jaw) = stray_jaw_job(None);
    let piece = stop(&mut j, 1.0, 11.0, 0.0);
    assert_eq!(j.holds().len(), 1);
    // Import the same box 0.01 mm higher over the jaw.
    let shape = solid([-62.5, 0.0, 0.01], [62.5, 20.0, 20.01]);
    j.h.execute(&j.world, UpdateModel::new(&j.world, &jaw, Mesh::from_facets(shape)).expect("update"));
    let found = seat_check::findings(&j.world);
    assert!(j.holds().is_empty(), "{found:?}");
    let u: Vec<&Finding> = found.iter().filter(|f| f.level == Level::Unchecked && f.kind == "fixture_seat_not_checked").collect();
    assert_eq!(u.len(), 1, "{found:?}");
    let text = u[0].text();
    assert!(u[0].fixture == piece && text.contains(&piece) && text.contains(&jaw), "{text}");
}

#[test]
fn repaired_nested_jaw_reports_unchecked_with_both_names() {
    let nest = Nest { shape: NestShape::Circle { diameter: 40.0, centre: [0.0, 0.0] }, depth: 20.0, clearance: 0.0 };
    let (mut j, jaw) = stray_jaw_job(Some(nest));
    // Stand the block in the solid wall beside the nest.
    let piece = j.block([20.0, 20.0, 20.0], spot(80.0, 23.0, 0.0, 0.0));
    assert_eq!(j.holds().len(), 1);
    let cmd = RepairModel::new(&j.world, &jaw, 1.0, 256).expect("repair");
    j.h.execute(&j.world, cmd);
    let found = seat_check::findings(&j.world);
    assert!(j.holds().is_empty(), "{found:?}");
    let u: Vec<&Finding> = found.iter().filter(|f| f.level == Level::Unchecked && f.kind == "fixture_seat_not_checked").collect();
    assert_eq!(u.len(), 1, "{found:?}");
    let text = u[0].text();
    assert!(u[0].fixture == piece && text.contains(&piece) && text.contains(&jaw), "{text}");
}

#[test]
fn imported_shape_over_jaw_with_piece_clear_gives_no_finding() {
    let (mut j, jaw) = stray_jaw_job(None);
    // Piece well clear of the jaw's box (behind at Y = 80).
    j.block([20.0, 20.0, 20.0], spot(80.0, 80.0, 0.0, 0.0));
    let shape = solid([-62.5, 0.0, 0.01], [62.5, 20.0, 20.01]);
    j.h.execute(&j.world, UpdateModel::new(&j.world, &jaw, Mesh::from_facets(shape)).expect("update"));
    let found = seat_check::findings(&j.world);
    assert!(found.iter().all(|f| f.kind != "fixture_seat_not_checked" && f.level != Level::Hold), "{found:?}");
}

#[test]
fn sized_jaw_keeps_exact_hold_words() {
    let (mut j, jaw) = stray_jaw_job(None);
    let piece = stop(&mut j, 1.0, 11.0, 0.0);
    let holds = j.holds();
    assert_eq!(holds.len(), 1, "{holds:?}");
    let want = format!("it stands 11.000 mm in the soft jaw '{jaw}'. On the machine it cannot stand there: move it clear of the steel (the shortest way is 11.000 mm)");
    assert_eq!(holds[0].fixture, piece);
    assert_eq!(holds[0].what, want);
}
