//! Linked-model re-import planning (#5127): one parsed import becomes one
//! validated UpdateModel for every model linked to the same file, wrapped
//! as one history entry. Provenance: CamCraft's own command batching rules.

use std::path::Path;

use flecs_ecs::prelude::World;
use serde_json::{Value, json};

use crate::commands::{BatchCommand, Command, CommandError, ImportModel, UpdateModel};
use crate::schema::ModelSource;

/// A fully validated one-step update of every model linked to one file.
pub struct LinkedModelUpdate {
    names: Vec<String>,
    summaries: Vec<String>,
    picks: Vec<(String, Value)>,
    batch: BatchCommand,
}

impl LinkedModelUpdate {
    /// Construct every update before any one of them reaches history.
    pub fn new(
        world: &World,
        import: &ImportModel,
        path: &Path,
        project: Option<&Path>,
    ) -> Result<Option<Self>, CommandError> {
        let links = crate::model_source::linked_models_at(world, path, project);
        if links.is_empty() {
            return Ok(None);
        }
        let digest = import
            .source
            .as_ref()
            .map(|source| source.sha256.clone())
            .ok_or_else(|| {
                CommandError::Invalid(format!(
                    "cannot update linked models from {}: the import has no file digest",
                    path.display()
                ))
            })?;
        let mut names = Vec::with_capacity(links.len());
        let mut summaries = Vec::with_capacity(links.len());
        let mut picks = Vec::new();
        let mut commands: Vec<Box<dyn Command>> = Vec::with_capacity(links.len());
        for (name, link) in links {
            let source = ModelSource {
                path: link.path,
                sha256: digest.clone(),
            };
            let update = update(world, &name, import, source)?;
            summaries.push(update.summary());
            if let Some(report) = update.follow_report().to_json() {
                picks.push((name.clone(), report));
            }
            names.push(name);
            commands.push(Box::new(update));
        }
        Ok(Some(Self {
            names,
            summaries,
            picks,
            batch: BatchCommand::new(
                format!("Update linked models from {}", path.display()),
                commands,
            ),
        }))
    }

    /// The updated model names, in document name order.
    #[must_use]
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// A single-target summary or every target and its summary.
    #[must_use]
    pub fn summary(&self) -> String {
        if self.names.len() == 1 {
            return self.summaries[0].clone();
        }
        self.names
            .iter()
            .zip(&self.summaries)
            .map(|(name, summary)| format!("{name} ({summary})"))
            .collect::<Vec<_>>()
            .join("; ")
    }

    /// Follow reports, preserving the old one-target shape.
    #[must_use]
    pub fn picks(&self) -> Option<Value> {
        if self.names.len() == 1 {
            return self.picks.first().map(|(_, report)| report.clone());
        }
        if self.picks.is_empty() {
            return None;
        }
        Some(json!({
            "models": self
                .picks
                .iter()
                .map(|(name, report)| json!({ "model": name, "picks": report }))
                .collect::<Vec<_>>(),
        }))
    }

    /// Execute this plan as one history entry.
    #[must_use]
    pub fn into_command(self) -> BatchCommand {
        self.batch
    }
}

fn update(
    world: &World,
    name: &str,
    import: &ImportModel,
    source: ModelSource,
) -> Result<UpdateModel, CommandError> {
    Ok(UpdateModel::new(world, name, import.mesh.clone())?
        .with_fidelity(import.coarse_mm)
        .with_file_tolerance(import.file_tolerance)
        .with_hole(import.hole.clone())
        .with_budget(import.facet_budget)
        .with_step_source(import.step_source.clone())
        .with_source(Some(source))
        .with_source_faces(import.source_faces.clone()))
}
