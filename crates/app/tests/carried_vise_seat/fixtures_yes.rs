//! #10170: a test of another law reads its verdict behind the question of the post. The user says yes to each question
//! that waits, and each one may name only the fixtures that the test knows. A yes takes away the question and no refusal.
//! The usual job with a vise in each of two setups has one question, and a change of a feed has none.
//! Provenance: our own post law.

use super::*;
use camcraft_app::commands::ConfirmFixturesOff;
use camcraft_app::fixture_elsewhere::questions;

/// Yes to each question that waits. The setups that asked, in program order.
pub(super) fn yes_to_each(world: &World, h: &mut History, known: &[&str]) -> Vec<String> {
    let waits: Vec<_> = questions(world).into_iter().filter(|q| !q.answered).collect();
    let mut asked = Vec::new();
    for q in waits {
        assert!(q.fixtures.iter().all(|f| known.contains(&f.fixture.as_str())), "only {known:?}: {q:?}");
        let cuts = q.setup.expect("a setup that cuts");
        h.execute(world, ConfirmFixturesOff::yes(world, &cuts).expect("the question waits"));
        asked.push(cuts);
    }
    asked
}

/// What `judge` says after a yes to each question. The answers are undone then, so the history is the one of before.
pub(super) fn behind_the_question<T>(world: &World, h: &mut History, known: &[&str], judge: impl FnOnce(&World) -> T) -> T {
    let asked = yes_to_each(world, h, known);
    let said = judge(world);
    for _ in asked {
        assert!(h.undo(world), "the answer");
    }
    said
}

/// Setup1 faces the block in its own vise, and Setup2 holds it turned over in a second one.
#[test]
fn two_vises_are_one_question_and_a_feed_asks_nothing() {
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let cmd = fit(&world, 0.0).expect("fits");
    let second = cmd.name().to_owned();
    h.execute(&world, cmd);
    op(&world, &mut h, "Outline", part(), contour(27.0, 13.0));
    activate(&world, &mut h, "Setup1");
    let cmd = InsertVise::new(&world, &low_vise(12.0), Some("Setup1"), VisePlacement::FitStockTurned(0.0)).expect("fits");
    let first = cmd.name().to_owned();
    h.execute(&world, cmd);
    again_all(&world, &mut h);
    // The vise of Setup1 is another question, of Setup2: each setup asks one time about the vise of the other one.
    let asked: Vec<_> = questions(&world).into_iter().map(|q| (q.setup.unwrap_or_default(), q.fixtures.into_iter().map(|f| f.fixture).collect::<Vec<_>>())).collect();
    assert_eq!(asked, [("Setup1".to_owned(), vec![second.clone()]), ("Setup2".to_owned(), vec![first.clone()])]);
    assert_eq!(yes_to_each(&world, &mut h, &[&first, &second]), ["Setup1", "Setup2"]);
    posting::post_setup_unwritten(&world).expect("posts after the answers");
    let mut slower = face(27.0);
    if let OpParams::Face { feed, .. } = &mut slower {
        *feed *= 0.5;
    }
    h.execute(&world, EditOperationParams::new(&world, "Top", slower).expect("the feed"));
    again_all(&world, &mut h);
    assert!(questions(&world).iter().all(|q| q.answered), "{:?}", questions(&world));
    posting::post_setup_unwritten(&world).expect("a new feed asks nothing");
}

fn again_all(world: &World, h: &mut History) {
    for name in ["Top", "Outline"] {
        h.execute(world, GenerateOperation::new(world, name).expect(name));
    }
}
