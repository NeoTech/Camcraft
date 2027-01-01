//! #10170: a test of another law reads its verdict behind the question of the post. The user says yes to each question
//! that waits, and each one may name only the fixtures that the test knows. A yes takes away the question and no refusal.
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
