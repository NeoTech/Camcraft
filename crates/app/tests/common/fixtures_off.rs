//! #10170: a fixture of a later setup that stands where an earlier setup cuts holds the post, and
//! the user says one time that it is off the machine. Provenance: our own post law.

use camcraft_app::commands::{ConfirmFixturesOff, History};
use camcraft_app::fixture_elsewhere::questions;
use flecs_ecs::prelude::World;

/// The user says yes to the one question that waits. It is about `cuts`, and names `fixture`.
pub fn confirm(world: &World, h: &mut History, cuts: &str, fixture: &str) {
    let waits: Vec<_> = questions(world).into_iter().filter(|q| !q.answered).collect();
    assert!(
        waits.len() == 1 && waits[0].setup.as_deref() == Some(cuts) && waits[0].fixtures.iter().map(|f| f.fixture.as_str()).eq([fixture]),
        "one question of {cuts} about {fixture}: {waits:?}"
    );
    h.execute(world, ConfirmFixturesOff::yes(world, cuts).expect("the question waits"));
}
