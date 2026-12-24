//! Align every member of one model group to a setup's Z=0 plane (#4725).
//!
//! Provenance: rigid placement of imported shop parts, using this
//! repository's planar-feature topology and command model. No vendor
//! implementation or material is used.

use std::collections::HashSet;

use flecs_ecs::prelude::World;

use crate::commands::{BatchCommand, Command, CommandError, MoveModel};
use crate::geometry::{Point3, quat_conjugate, quat_rotate_point, support_plane};
use crate::model;
use crate::model_group;
use crate::schema::Location;
use crate::setup;
use crate::setup_align;

/// A member whose move is not longer than this, in mm, stands on Z=0
/// already: the rest is the rounding of an earlier alignment.
const AT_PLANE_TOL_MM: f64 = 1e-6;

/// One solved member in the alignment command.
#[derive(Clone, Debug, PartialEq)]
pub struct ModelGroupZPlaneMember {
    /// Persistent model key.
    pub name: String,
    /// Lowest member Z in the chosen setup frame before the move.
    pub lower_z: f64,
    /// Setup-frame translation on Z.
    pub z_delta: f64,
    /// Stock names this member's `MoveModel` carries.
    pub following_stock: Vec<String>,
    /// Fixture-clash warnings carried by this member's `MoveModel`.
    pub warnings: Vec<String>,
}

/// One all-or-refused, one-step group placement.
///
/// Construction solves and builds every inner `MoveModel` command without
/// writing the world. Applying the wrapper runs the prepared batch; undo
/// reverses it and restores each command's exact snapshots.
pub struct AlignModelGroupToZPlane {
    key: String,
    name: String,
    setup: Option<String>,
    members: Vec<ModelGroupZPlaneMember>,
    batch: BatchCommand,
}

impl AlignModelGroupToZPlane {
    /// Prepare the named stable group in `setup`, or in the active setup
    /// when `setup` is omitted.
    pub fn new(world: &World, key: &str, setup: Option<&str>) -> Result<Self, CommandError> {
        let entity = model::find_by_name(world, key)
            .ok_or_else(|| CommandError::NotFound(key.to_owned()))?;
        let definition = model_group::definition_of(world, &entity)
            .ok_or_else(|| CommandError::Invalid(format!("'{key}' is not a model group")))?;
        let setup = match setup {
            Some(name) if !setup::exists(world, name) => {
                return Err(CommandError::Invalid(format!("no setup named '{name}'")));
            }
            Some(name) => Some(name.to_owned()),
            None => setup::active(world),
        };
        if definition.members.is_empty() {
            return Err(CommandError::Invalid(format!(
                "model group '{}' has no members to align",
                definition.label
            )));
        }

        let alignment = setup
            .as_deref()
            .and_then(|name| setup_align::stored(world, name));
        let mut commands: Vec<Box<dyn Command>> = Vec::with_capacity(definition.members.len());
        let mut members = Vec::with_capacity(definition.members.len());
        let mut seen = HashSet::new();

        for name in &definition.members {
            if !seen.insert(name.as_str()) {
                return Err(CommandError::Invalid(format!(
                    "model group '{}' names member '{name}' more than once",
                    definition.label
                )));
            }
            let member = member_plan(world, name, setup.as_deref(), alignment, &definition.label)?;
            let (plan, command) = member;
            members.push(plan);
            commands.push(Box::new(command));
        }
        if members.iter().all(|member| member.z_delta.abs() <= AT_PLANE_TOL_MM) {
            return Err(CommandError::Invalid(format!(
                "model group '{}' is already on setup Z=0: no member moves",
                definition.label
            )));
        }

        let batch = BatchCommand::new(
            format!("Align model group {} to Z=0", definition.label),
            commands,
        );
        Ok(Self {
            key: key.to_owned(),
            name: definition.label,
            setup,
            members,
            batch,
        })
    }

    /// Stable group key.
    #[must_use]
    pub fn key(&self) -> &str {
        &self.key
    }

    /// Display label at construction.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The exact setup frame this command uses.
    #[must_use]
    pub fn setup(&self) -> Option<&str> {
        self.setup.as_deref()
    }

    /// Every solved member, in stored group order.
    #[must_use]
    pub fn members(&self) -> &[ModelGroupZPlaneMember] {
        &self.members
    }

    /// One history entry can contain several member moves.
    #[must_use]
    pub fn move_count(&self) -> usize {
        self.batch.len()
    }
}

fn member_plan(
    world: &World,
    name: &str,
    setup: Option<&str>,
    alignment: Option<Location>,
    group: &str,
) -> Result<(ModelGroupZPlaneMember, MoveModel), CommandError> {
    let entity = model::find_by_name(world, name).ok_or_else(|| {
        CommandError::Invalid(format!(
            "model group '{group}' cannot align member '{name}': the member does not exist"
        ))
    })?;
    if !model_group::groupable_model(world, name) {
        return Err(CommandError::Invalid(format!(
            "model group '{group}' cannot align member '{name}': it is not an ordinary part model"
        )));
    }
    let previous = model::transform_of(world, &entity).unwrap_or_default();
    let posed = setup_align::pose_in(world, &entity, setup)
        .ok_or_else(|| CommandError::Invalid(format!("member '{name}' has no placement")))?;
    let facets = model::facets_of(world, &entity).ok_or_else(|| {
        CommandError::Invalid(format!(
            "model group '{group}' cannot align member '{name}': the member carries no geometry"
        ))
    })?;
    let features = model::features_of(world, &entity).ok_or_else(|| {
        CommandError::Invalid(format!(
            "model group '{group}' cannot align member '{name}': the member carries no geometry"
        ))
    })?;
    let solved = support_plane::solve_z_plane_support(&facets, &features, posed.pos, posed.rot)
        .map_err(|error| {
            CommandError::Invalid(format!(
                "model group '{group}' cannot align member '{name}': {error}"
            ))
        })?;

    let shown_delta = Point3::new(0.0, 0.0, solved.z_delta);
    let document_delta = alignment.map_or(shown_delta, |at| {
        quat_rotate_point(quat_conjugate(at.rot), shown_delta)
    });
    let target = Location {
        pos: Point3::new(
            previous.pos.x + document_delta.x,
            previous.pos.y + document_delta.y,
            previous.pos.z + document_delta.z,
        ),
        rot: previous.rot,
    };
    let command = MoveModel::new(world, name, target).map_err(|error| {
        CommandError::Invalid(format!(
            "model group '{group}' cannot align member '{name}': {error}"
        ))
    })?;
    let following_stock = command.following_stock().map(str::to_owned).collect();
    let warnings = command.warning().into_iter().map(str::to_owned).collect();
    Ok((
        ModelGroupZPlaneMember {
            name: name.to_owned(),
            lower_z: solved.lower_z,
            z_delta: solved.z_delta,
            following_stock,
            warnings,
        },
        command,
    ))
}

impl Command for AlignModelGroupToZPlane {
    fn apply(&self, world: &World) {
        self.batch.apply(world);
    }

    fn invert(&self, world: &World) {
        self.batch.invert(world);
    }
}
