//! #8636, #8811: a new version of a part can hold its shape turned. The
//! direction of a pattern folder stays, as after a turn of the part (#8412),
//! and so do the places that an operation stores. A turn cannot be read safely
//! from a new mesh. So each new shape of an entity that an operation cuts
//! asks for a review, in the same undo step, and the post waits: the folder
//! for the direction of its copies, the operation for its places.
//! Provenance: our own pattern folder and review note laws.

use flecs_ecs::prelude::{Entity, World};

use crate::commands::turn_places::{Folders, Placed, cut_folders, placed_on, write_folders, write_placed};
use crate::geometry::{Mesh, revision};
use crate::model;

/// What a new version asks to review.
#[derive(Default)]
pub(super) struct Asked {
    folders: Folders,
    places: Placed,
}

impl Asked {
    /// The folders and the operations that the new `mesh` of `name` (and of
    /// its `FromModel` stock `copies`) asks to review. The same shape again
    /// asks nothing.
    pub(super) fn of(world: &World, name: &str, entity: &Entity, copies: &[Entity], mesh: &Mesh) -> Self {
        let mut names = vec![name.to_owned()];
        names.extend(copies.iter().filter_map(|copy| model::name_of(world, copy)));
        let part = !model::is_fixture(world, entity);
        let asked = Self { folders: cut_folders(world, &names), places: placed_on(world, &names, part) };
        if asked.folders.is_empty() && asked.places.is_empty() {
            return asked;
        }
        let new = revision::signature(&model::features_of_local(&mesh.facets));
        if model::geometry_signature(world, entity) == Some(new) { Self::default() } else { asked }
    }

    pub(super) fn write(&self, world: &World, forward: bool) {
        write_folders(world, &self.folders, forward);
        write_placed(world, &self.places, forward);
    }
}
