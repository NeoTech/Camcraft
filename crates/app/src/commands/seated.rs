//! A step of the history with the active setup that it ran at. The window can look at
//! another setup between two steps without a step of its own (`ActivateSetup::follow`),
//! so an undo or a redo runs at the setup of its step, and the look stays when the step
//! itself does not move it.
//! Provenance: our own command law; no vendor material.

use flecs_ecs::prelude::World;

use super::Command;
use crate::setup;

pub(super) struct Seated {
    command: Box<dyn Command>,
    before: Option<String>,
    after: Option<String>,
}

impl Seated {
    /// Run `command` for the first time.
    pub(super) fn run(world: &World, command: impl Command + 'static) -> Self {
        let before = setup::stored_active(world);
        command.apply(world);
        Self { command: Box::new(command), before, after: setup::stored_active(world) }
    }
}

/// `step` with `at` as the active setup.
fn under(world: &World, at: &Option<String>, step: impl FnOnce(&World)) {
    let shown = setup::stored_active(world);
    if shown == *at {
        return step(world);
    }
    setup::set_active(world, at.clone());
    step(world);
    if setup::stored_active(world) == *at {
        setup::set_active(world, shown);
    }
}

impl Command for Seated {
    fn apply(&self, world: &World) {
        under(world, &self.before, |w| self.command.apply(w));
    }

    fn invert(&self, world: &World) {
        under(world, &self.after, |w| self.command.invert(w));
    }

    fn undo_refusal(&self) -> Option<&'static str> {
        self.command.undo_refusal()
    }
}

#[cfg(test)]
mod tests {
    use super::super::{ActivateSetup, Command, CreateSetup, History};
    use crate::setup;
    use flecs_ecs::prelude::World;
    use std::sync::{Arc, Mutex};

    /// Writes down the setup that each run sees.
    struct Sees(Arc<Mutex<Vec<String>>>);

    impl Command for Sees {
        fn apply(&self, w: &World) {
            self.0.lock().expect("a list").push(setup::active(w).unwrap_or_default());
        }
        fn invert(&self, w: &World) {
            self.apply(w);
        }
    }

    #[test]
    fn a_step_goes_back_at_its_own_setup_and_the_look_stays() {
        let w = crate::world::new_world();
        let mut h = History::default();
        h.execute(&w, CreateSetup::new(&w, Some("A"), None).expect("A"));
        h.execute(&w, CreateSetup::new(&w, Some("B"), None).expect("B"));
        let look = |to: &str| ActivateSetup::new(&w, Some(to)).expect(to).follow(&w);
        let active = || setup::active(&w).unwrap_or_default();
        let seen = Arc::new(Mutex::new(Vec::new()));
        look("A");
        h.execute(&w, Sees(Arc::clone(&seen)));
        look("B");
        assert!(h.undo(&w));
        assert_eq!(active(), "B", "the look stays");
        assert!(h.redo(&w));
        assert_eq!(active(), "B");
        assert_eq!(*seen.lock().expect("a list"), ["A", "A", "A"], "each run at the setup of the step");
        // A step that moves the cursor itself still does.
        h.execute(&w, ActivateSetup::new(&w, Some("A")).expect("A"));
        assert!(h.undo(&w));
        assert_eq!(active(), "B");
    }
}
