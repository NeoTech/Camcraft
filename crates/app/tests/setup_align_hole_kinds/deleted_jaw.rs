//! #10170: the question of the post goes away with its fixture. So a step that can take a place from an
//! operation leaves its note, and that note holds the post also when the jaw is deleted.
//! Provenance: the case of the early read of pull request #10402 (the decision of its lead), over the job of
//! `turn_fixture_casting`.
use super::import_into_casting::{JAW, jaw, jaw_of_setup2, no_jaw, plain_jaw, tag_for, typed_heights};
use super::turn_casting::{floor, reviewed};
use super::turn_fixture_casting::{casting, program};
use super::version_into_casting::import_over;
use super::version_places::own_notes;
use super::*;
use camcraft_app::commands::ImportFixture;
use camcraft_app::commands::turn_places::{LOOSE, VERSION};

/// The note holds the post when the jaw is gone, and a review ends the hold.
fn held_when_the_jaw_is_gone(world: &World, h: &mut History, note: &str, what: &str) {
    assert_eq!(own_notes(world, "Slot"), [note], "{what}");
    no_jaw(world, h);
    let why = program(world, h).expect_err(what);
    assert!(why.contains("Slot") && why.contains(note), "{what}: {why}");
    reviewed(world, h);
    program(world, h).unwrap_or_else(|why| panic!("{what}: posts after the review: {why}"));
}

/// The body stood in the stock of Setup1 before it got the tag of Setup2, so it can be the part.
#[test]
fn a_tag_of_another_setup_holds_the_post_also_when_the_jaw_is_deleted() {
    for import in [false, true] {
        let (world, mut h) = casting();
        floor(&world, 6.0);
        plain_jaw(&world, &mut h, -30.0);
        reviewed(&world, &mut h);
        if import {
            import_over(&world, &mut h, JAW, jaw(-30.0));
        } else {
            tag_for(&world, &mut h, "Setup2");
        }
        held_when_the_jaw_is_gone(&world, &mut h, LOOSE, &format!("by an import of the same shape: {import}"));
    }
}

/// One import gives a jaw of Setup2 the tag of Setup1 and a shape in its casting. The update reads the tag
/// that the jaw has before, so the import asks the operations of Setup1.
#[test]
fn an_import_that_brings_a_jaw_into_its_new_setup_asks_there() {
    for kind in [OpType::Slot, OpType::Face, OpType::Pocket, OpType::Contour] {
        let (world, mut h) = casting();
        typed_heights(&world, kind);
        jaw_of_setup2(&world, &mut h, -80.0);
        reviewed(&world, &mut h);
        let import = ImportModel::from_mesh(JAW, Mesh::from_facets(jaw(-30.0)));
        h.execute(&world, ImportFixture::new(&world, import, Some("Setup1")).expect("the import for Setup1"));
        held_when_the_jaw_is_gone(&world, &mut h, VERSION, &format!("{kind:?}"));
    }
}
