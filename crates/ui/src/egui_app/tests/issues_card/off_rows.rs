//! #10170: a fixture of another setup where a setup cuts has one row in Issues, the Fixture
//! check does not pass, and the row's button says yes in one undo step.
//! Gate map: covers ui::egui_app::issues_card (off_rows, checks, rows).
//! Provenance: our own tests over our own UI; no HSMWorks material.

use camcraft_app::accessory::Accessory;
use camcraft_app::commands::{AccessoryPlacement, ActivateSetup, CreateSetup, ImportModel, InsertAccessory, TagFixture};
use camcraft_app::geometry::{Mesh, Point3};
use camcraft_app::schema::Location;

use super::gap_rows::{fixture, job};
use crate::egui_app::issues_card::checks::Verdict;
use crate::egui_app::issues_card::off_rows::found;
use crate::egui_app::issues_card::rows::{self, Fix, Level};
use crate::state::State;

/// The faced block of `gap_rows` on its plate, and a post of Setup2 up through it at X`x`.
fn with_a_post(x: f64) -> State {
    let mut st = job(-3.0);
    let (w, h) = (&st.world, &mut st.history);
    for name in ["Setup1", "Setup2"] {
        if camcraft_app::setup::def_of(w, name).is_none() {
            h.execute(w, CreateSetup::new(w, Some(name), None).expect(name));
        }
    }
    h.execute(w, ActivateSetup::new(w, Some("Setup1")).expect("activate"));
    let block = Accessory::Block { length: 10.0, width: 10.0, height: 20.0 };
    let place = AccessoryPlacement::At(Location { pos: Point3::new(x, 0.0, 0.0), ..Default::default() });
    h.execute(w, InsertAccessory::new(w, &block, Some("Setup2"), place).expect("the post"));
    st.doc_version += 1;
    st
}

fn off_rows(st: &State) -> Vec<rows::IssueRow> {
    rows::collect(st).into_iter().filter(|r| matches!(r.fix, Fix::FixturesOff(_))).collect()
}

#[test]
fn the_question_has_one_row_and_its_button_is_one_undo_step() {
    let mut st = with_a_post(0.0);
    let found = off_rows(&st);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].level == Level::Failed && found[0].cause.contains("stand where Setup1 cuts, or close to it"), "{found:?}");
    assert_eq!(fixture(&st), Verdict::Failed);
    let gate = camcraft_app::posting::verification_gate(&st.world);
    assert_eq!(gate.iter().filter(|p| p.starts_with(found[0].cause.as_str())).count(), 1, "the post says the same: {gate:?}");

    crate::egui_app::issues_card::apply(&mut st, found[0].fix.clone());
    assert!(off_rows(&st).is_empty());
    assert_ne!(fixture(&st), Verdict::Failed);
    let (w, h) = (&st.world, &mut st.history);
    h.undo(w);
    st.doc_version += 1;
    assert_eq!(off_rows(&st).len(), 1);
}

/// No yes covers a body with no shape, so its row has no button for a yes and goes to the body.
#[test]
fn a_fixture_that_nobody_can_read_has_no_button_for_a_yes() {
    let mut st = with_a_post(200.0);
    let (w, h) = (&st.world, &mut st.history);
    h.execute(w, ImportModel::from_mesh("Lost", Mesh::from_facets(Vec::new())));
    h.execute(w, TagFixture::new(w, "Lost", Some("Setup2")).expect("the tag"));
    st.doc_version += 1;
    assert!(off_rows(&st).is_empty());
    let rows: Vec<_> = rows::collect(&st).into_iter().filter(|r| r.cause.contains("No yes covers 'Lost' (Setup2)")).collect();
    assert!(rows.len() == 1 && rows[0].fix == Fix::ShowFixture("Lost".into()) && rows[0].level == Level::Failed, "{rows:?}");
}

/// One fixture can be read and one cannot: a yes for the first one is stored, and then the row goes to the other.
#[test]
fn after_the_yes_for_the_others_the_row_goes_to_the_fixture_that_nobody_can_read() {
    let mut st = with_a_post(0.0);
    let (w, h) = (&st.world, &mut st.history);
    h.execute(w, ImportModel::from_mesh("Lost", Mesh::from_facets(Vec::new())));
    h.execute(w, TagFixture::new(w, "Lost", Some("Setup2")).expect("the tag"));
    st.doc_version += 1;
    let found = off_rows(&st);
    assert_eq!(found.len(), 1, "{found:?}");
    crate::egui_app::issues_card::apply(&mut st, found[0].fix.clone());
    st.doc_version += 1;
    assert!(off_rows(&st).is_empty(), "the yes is stored, and the same button can do no more");
    let left: Vec<_> = rows::collect(&st).into_iter().filter(|r| r.fix == Fix::ShowFixture("Lost".into()) && r.level == Level::Failed).collect();
    assert_eq!(left.len(), 1, "{left:?}");
    let gate = camcraft_app::posting::verification_gate(&st.world);
    let held: Vec<_> = gate.iter().filter(|p| p.contains("No yes covers 'Lost' (Setup2)")).collect();
    assert!(held.len() == 1 && !held[0].contains("before a person says yes"), "{held:?}");
}

/// The paths are read once for each change of the document.
#[test]
fn a_still_frame_reads_no_path() {
    let mut st = with_a_post(0.0);
    let first = found(&st);
    assert!(std::sync::Arc::ptr_eq(&first, &found(&st)));
    st.doc_version += 1;
    assert!(!std::sync::Arc::ptr_eq(&first, &found(&st)));
}

#[test]
fn a_fixture_beside_the_stock_has_no_row() {
    assert!(off_rows(&with_a_post(200.0)).is_empty());
}
