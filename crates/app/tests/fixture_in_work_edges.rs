//! #9034: meshes and setups at the edge of the check. An inside-out bar,
//! an open mesh, an open sheet, a coarse import, a new block in a new
//! hold, a setup without operations, a bar of the same section and a
//! reference body each post, hold or are named as not judged.
//! Provenance: our own bars and boxes over plain clamping practice
//! (machine-tool handbooks); no vendor material consulted.
//!
//! Gate map (#9034): covers app::fixture_in_work, app::fixture_clash,
//! app::posting (the `fixture_in_work` gate kind).
//! Lane shape (M4.4): all tests here run in seconds.

mod fixture_in_work_common;

use camcraft_app::commands::{AlignPartToSetup, CreateOperation, CreateSetup, ImportModel, SetSetupRelative, SetSetupStockSource, TagFixture};
use camcraft_app::fixture_in_work::{NOT_JUDGED, judge};
use camcraft_app::geometry::{Mesh, Triangle, cube};
use camcraft_app::operation::SrcRef;
use camcraft_app::posting;
use camcraft_app::setup_align::AlignPreset;
use camcraft_app::setup_stock::StockSource;
use fixture_in_work_common::*;

#[test]
fn an_inside_out_bar_on_the_stock_only_touches() {
    let inside_out = |z0: f64| {
        let (world, mut h) = job(23.0);
        let turned = cube(p(-10.0, -10.0, z0), p(10.0, 10.0, z0 + 10.0)).facets.iter().map(|t| Triangle::new(t.a, t.c, t.b)).collect();
        h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(turned)));
        h.execute(&world, TagFixture::new(&world, "bar", Some("Setup1")).expect("tag"));
        problems(&world)
    };
    assert_eq!(inside_out(12.0), Vec::<String>::new());
    assert_eq!(inside_out(11.0).len(), 1);
}

#[test]
fn a_setup_without_operations_between_two_others_ends_the_cuts() {
    // Setup1 cuts, Setup2 turns the part over with a new block and has no
    // operation, Setup3 turns it back with a new block: nobody cut that one.
    let (world, mut h) = job(10.0);
    for (name, before, turn) in [("Setup2", "Setup1", AlignPreset::FlipX), ("Setup3", "Setup2", AlignPreset::AsModelled)] {
        h.execute(&world, CreateSetup::new(&world, None, Some(before)).expect("setup"));
        h.execute(&world, AlignPartToSetup::preset(&world, name, turn).expect("turn"));
        h.execute(&world, block(&world));
        h.execute(&world, SetSetupStockSource::new(&world, name, StockSource::Own).expect("own stock"));
    }
    face_op(&world, &mut h, "Face3", 23.0);
    bar(&world, &mut h, 100.0, 11.0, 21.0, "Setup3");
    let found = judge(&world);
    assert!(found.problems.len() == 1 && found.problems[0].contains("the stock '"), "{found:?}");
}

#[test]
fn a_part_beside_the_block_that_an_operation_machines_is_judged() {
    let (world, mut h) = job(11.0);
    h.execute(&world, ImportModel::from_mesh("second", cube(p(200.0, -10.0, 0.0), p(300.0, 10.0, 10.0))));
    h.execute(&world, ImportModel::from_mesh("far", cube(p(240.0, -50.0, 5.0), p(260.0, 50.0, 15.0))));
    h.execute(&world, TagFixture::new(&world, "far", Some("Setup1")).expect("tag"));
    assert_eq!(problems(&world), Vec::<String>::new(), "a reference body");
    let src = SrcRef::Entity("second".into());
    h.execute(&world, CreateOperation::new(&world, "Face2", TOOL, src, face(16.0)).expect("create"));
    let found = problems(&world);
    assert!(found.len() == 1 && found[0].contains("the part 'second'"), "{found:?}");
}

#[test]
fn an_overlap_that_only_the_import_error_excuses_is_named() {
    let coarse = |z0: f64| {
        let (world, mut h) = job(23.0);
        let mesh = cube(p(-10.0, -50.0, z0), p(10.0, 50.0, z0 + 10.0));
        h.execute(&world, ImportModel::from_mesh("bar", mesh).with_fidelity(Some(1.0)));
        h.execute(&world, TagFixture::new(&world, "bar", Some("Setup1")).expect("tag"));
        judge(&world)
    };
    let within = coarse(11.4);
    assert!(within.problems.is_empty(), "{within:?}");
    assert!(within.not_judged.is_some_and(|s| s.contains("fixture 'bar' against the stock '")));
    assert_eq!(coarse(10.8).problems.len(), 1, "1.2 mm is more than the error");
    let touching = coarse(12.0);
    assert!(touching.problems.is_empty() && touching.not_judged.is_none(), "{touching:?}");
}

/// The known error of an open mesh does not hide that nobody can judge it.
#[test]
fn an_open_mesh_that_overlaps_by_less_than_its_import_error_is_named() {
    let open = |z0: f64| {
        let (world, mut h) = job(23.0);
        let mut f = cube(p(-10.0, -50.0, z0), p(10.0, 50.0, z0 + 10.0)).facets.to_vec();
        f.pop();
        h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(f)).with_fidelity(Some(1.0)));
        h.execute(&world, TagFixture::new(&world, "bar", Some("Setup1")).expect("tag"));
        judge(&world)
    };
    let within = open(11.4);
    assert!(within.problems.is_empty(), "{within:?}");
    assert!(within.not_judged.as_deref().is_some_and(|s| s.contains("fixture 'bar' against the stock '")), "{within:?}");
    let touching = open(12.0);
    assert!(touching.problems.is_empty() && touching.not_judged.is_none(), "{touching:?}");
}

#[test]
fn an_open_sheet_that_lies_on_the_stock_only_touches() {
    // One square facet pair that faces up: no side of it is its own.
    let sheet = |z: f64| {
        let (world, mut h) = job(23.0);
        let (a, b, c, d) = (p(-9.0, -9.0, z), p(9.0, -9.0, z), p(9.0, 9.0, z), p(-9.0, 9.0, z));
        let facets = vec![Triangle::new(a, b, c), Triangle::new(a, c, d)];
        h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(facets)));
        h.execute(&world, TagFixture::new(&world, "bar", Some("Setup1")).expect("tag"));
        problems(&world)
    };
    assert_eq!(sheet(12.0), Vec::<String>::new());
    assert_eq!(sheet(6.0).len(), 1, "6 mm down");
}

#[test]
fn a_new_block_in_a_new_hold_is_judged_whole() {
    let (world, mut h) = job(10.0);
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipX).expect("flip"));
    h.execute(&world, block(&world));
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::Own).expect("own stock"));
    face_op(&world, &mut h, "Face2", 23.0);
    // The turned part lies at Z 0..10, its block at Z 0..12: the bar is
    // 1 mm in the block and over the part.
    bar(&world, &mut h, 100.0, 11.0, 21.0, "Setup2");
    let found = problems(&world);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("the stock '") && !found[0].contains("the part '"), "{found:?}");
}

#[test]
fn stock_that_a_setup_takes_over_is_left_to_the_carried_clause() {
    let (world, mut h) = job(10.0);
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, SetSetupRelative::link(&world, "Setup2", "Setup1", [0.0; 3]).expect("same as"));
    face_op(&world, &mut h, "Face2", 21.0);
    bar(&world, &mut h, 100.0, 10.0, 20.0, "Setup2");
    assert_eq!(problems(&world), Vec::<String>::new());
}

#[test]
fn a_fixture_of_a_setup_without_operations_is_not_judged() {
    let (world, mut h) = job(16.0);
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    bar(&world, &mut h, 100.0, 5.0, 15.0, "Setup2");
    assert_eq!(problems(&world), Vec::<String>::new());
}

#[test]
fn a_bar_of_the_same_section_on_the_same_axis_is_held() {
    // The side faces of the two lie in the same planes: no two of them
    // cross. The end faces of the short bar tell.
    let (world, mut h) = job(16.0);
    h.execute(&world, ImportModel::from_mesh("bar", cube(p(-20.0, -10.0, 0.0), p(20.0, 10.0, 10.0))));
    h.execute(&world, TagFixture::new(&world, "bar", Some("Setup1")).expect("tag"));
    let found = problems(&world);
    assert!(found.len() == 1 && found[0].contains("the part 'part'"), "{found:?}");
}

#[test]
fn a_fixture_that_is_no_closed_mesh_is_named_as_not_judged() {
    // A bar without one of its facets: nobody can say what is inside it.
    let open = |z0: f64| {
        let (world, mut h) = job(16.0);
        let mut f = cube(p(-10.0, -50.0, z0), p(10.0, 50.0, z0 + 10.0)).facets.to_vec();
        f.pop();
        h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(f)));
        h.execute(&world, TagFixture::new(&world, "bar", Some("Setup1")).expect("tag"));
        world
    };
    let through = posting::verification_report(&open(5.0)).not_judged.unwrap_or_default();
    assert!(through.contains(NOT_JUDGED) && through.contains("fixture 'bar' against the part 'part'"), "{through}");
    assert!(through.contains("fixture 'bar' against the stock '"), "{through}");
    // On the stock the two boxes only touch: there is nothing to say.
    assert_eq!(judge(&open(12.0)).not_judged, None);
}

#[test]
fn a_reference_body_beside_the_job_is_not_in_the_machine() {
    let (world, mut h) = job(11.0);
    h.execute(&world, ImportModel::from_mesh("other", cube(p(200.0, 0.0, 0.0), p(260.0, 20.0, 10.0))));
    h.execute(&world, ImportModel::from_mesh("far", cube(p(220.0, -40.0, 0.0), p(240.0, 60.0, 10.0))));
    h.execute(&world, TagFixture::new(&world, "far", Some("Setup1")).expect("tag"));
    assert_eq!(problems(&world), Vec::<String>::new());
}
