//! #9767: between the copy of an operation on a DXF profile and its paste, the setup can
//! take a second stock, or its own box can change. That must not hide a jaw that came
//! into the box, or a part that is not in it any more.
//! Provenance: the job of the review of the pull request, over the plate of the parent
//! suite.
use super::turn_casting::{floor, reviewed};
use super::turn_fixture_casting::program;
use super::turn_profile_casting::on_the_line;
use super::version_places::own_notes;
use super::version_places_stock::block;
use super::*;
use camcraft_app::commands::turn_places::{LOOSE, Places};
use camcraft_app::commands::{ActivateSetup, CreateSetup, ImportFixture, MoveFixture, SetSetupStockSource};
use camcraft_app::setup_stock::StockSource;

const TOOL: &str = "EM-0400-2FL";

/// The plate in a box of its size in Setup1, and in a larger box of its own in Setup2.
/// The Slot is in Setup2 and stops above the plate. A jaw of Setup3 stands away.
fn job(profile: bool) -> (World, History) {
    let (world, mut h) = document(Case::Baked, TOOL);
    for _ in 0..2 {
        h.execute(&world, CreateSetup::new(&world, None, None).expect("a setup"));
    }
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
    own_box(&world, &mut h, 100.0, 0.0);
    let mut p = retype_params(&contour_params(), OpType::Slot as usize);
    let OpParams::Slot { a, b, width, top_z, .. } = &mut p else { panic!("expected Slot") };
    ((a.x, a.y), (b.x, b.y), *width, *top_z) = ((-34.0, 0.0), (-26.0, 0.0), 6.0, Height::fixed(10.0));
    h.execute(&world, CreateOperation::new(&world, "Slot", TOOL, SrcRef::Stock, p).expect("slot"));
    if profile {
        on_the_line(&world, &mut h);
    }
    floor(&world, 6.0);
    let jaw = ImportModel::from_mesh("jaw", Mesh::from_facets(block(8.0, 8.0, 20.0)));
    h.execute(&world, ImportFixture::new(&world, jaw, Some("Setup3")).expect("the jaw"));
    jaw_to(&world, &mut h, 200.0);
    reviewed(&world, &mut h);
    (world, h)
}

fn own_box(world: &World, h: &mut History, dx: f64, x: f64) {
    let at = Location { pos: Point3::new(x, 0.0, -10.0), ..Default::default() };
    h.execute(world, SetStock::new(world, StockShape::Box { dx, dy: 60.0, dz: 20.0 }, at).expect("the box of Setup2"));
}

fn jaw_to(world: &World, h: &mut History, x: f64) {
    let at = Location { pos: Point3::new(x, 0.0, 0.0), ..Default::default() };
    h.execute(world, MoveFixture::new(world, "jaw", at).expect("move the jaw"));
}

fn quarter(world: &World, h: &mut History) {
    h.execute(world, AlignPartToSetup::angles(world, "Setup2", [0.0, 0.0, 90.0]).expect("turn Setup2"));
}

fn takes_over(world: &World, h: &mut History) {
    h.execute(world, SetSetupStockSource::new(world, "Setup2", StockSource::FromPrevious).expect("the stock of Setup1"));
}

/// The notes of the paste, and the end of the post with the copy in the place of the Slot.
fn pasted(profile: bool, change: Step) -> (Vec<String>, Result<String, String>) {
    let (world, mut h) = job(profile);
    let slot = model::find_by_name(&world, "Slot").expect("the slot");
    let mut copy = model::operation_of(&world, &slot).expect("params");
    let (places, mut notes) = (Places::copy(&world, &copy), Vec::new());
    change(&world, &mut h);
    places.place(&world, "Pasted", &mut copy, &mut notes).expect("the paste is not refused");
    reviewed(&world, &mut h);
    let mut meta = model::operation_meta_of(&world, &slot);
    meta.needs_review.clone_from(&notes);
    slot.entity_view(&world).set(copy).set(meta);
    assert_eq!(own_notes(&world, "Slot"), notes);
    (notes, program(&world, &mut h))
}

type Step = fn(&World, &mut History);

/// The jaw comes into the box of Setup2, at the slot. No other check reads it there.
#[test]
fn a_paste_reads_a_jaw_in_the_box_also_when_the_setup_takes_a_second_stock() {
    let rows: [(&str, bool, bool, Step); 7] = [
        ("the turn, then the jaw", true, true, |w, h| { quarter(w, h); jaw_to(w, h, -30.0); }),
        ("the jaw, then the turn", true, true, |w, h| { jaw_to(w, h, -30.0); quarter(w, h); }),
        ("a second stock, a longer box, the jaw", true, true, |w, h| { takes_over(w, h); own_box(w, h, 110.0, 0.0); jaw_to(w, h, -30.0); }),
        ("the same, on the stock", false, true, |w, h| { takes_over(w, h); own_box(w, h, 110.0, 0.0); jaw_to(w, h, -30.0); }),
        ("the jaw", true, true, |w, h| jaw_to(w, h, -30.0)),
        ("no change", true, false, |_, _| ()),
        ("a move of the jaw beside the box", true, false, |w, h| jaw_to(w, h, 250.0)),
    ];
    let mut bad = Vec::new();
    for (what, profile, asks, change) in rows {
        let (notes, end) = pasted(profile, change);
        let held = end.as_ref().is_err_and(|why| why.contains("Slot") && why.contains(LOOSE));
        if notes.iter().any(|n| n == LOOSE) != asks || held != asks || end.is_ok() == asks {
            bad.push(format!("{what}: {notes:?}, {}", end.err().unwrap_or_else(|| "it posts".into())));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// The box of Setup2 goes away from the plate. The plate is still in the stock of Setup1,
/// which Setup2 takes now.
#[test]
fn a_paste_asks_when_the_part_left_the_box_and_is_in_the_second_stock() {
    let (notes, _) = pasted(true, |w, h| { takes_over(w, h); own_box(w, h, 100.0, 300.0); });
    assert!(notes.iter().any(|n| n == LOOSE), "{notes:?}");
}
