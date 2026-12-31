//! What a drawing program does not show is not cut (#10291): the entities of a layer that is
//! off (negative colour, group 62) or frozen (bit 1 of the layer's group 70), and entities
//! marked invisible (group 60 = 1). Each is left out and counted in the summary under a name
//! that says why and on which layer. A locked layer (bit 4) and a layer that is only frozen
//! by default in new viewports (bit 2) are shown, so they are read.
//!
//! In a block, an entity on layer "0" takes the layer of its INSERT, so it is judged where the
//! block is placed. A frozen or invisible INSERT hides the whole block; an INSERT on a layer
//! that is only off keeps what the block holds on layers that are shown.
//! Provenance: the group codes of Autodesk's published DXF Reference.
use super::pairs::Record;
use super::types::{DxfError, State};
use crate::drawing::{Drawing, Layer};

/// The start of each [`ImportSummary::skipped`](crate::drawing::ImportSummary::skipped) key of
/// hidden content.
const HIDDEN: &str = "hidden: ";

/// Whether `kind`, a key of the skipped entities, counts hidden content.
#[must_use]
pub fn is_hidden(kind: &str) -> bool {
    kind.starts_with(HIDDEN)
}

/// Why and on which layers `doc` had content left out as hidden; `None` when it had none.
#[must_use]
pub fn hidden_content(doc: &Drawing) -> Option<String> {
    let why: Vec<&str> = doc.summary.skipped.keys().filter_map(|k| k.strip_prefix(HIDDEN)).collect();
    (!why.is_empty()).then(|| why.join(", "))
}

/// Why a fixture profile refuses the skipped `kind`. Hidden content is refused too: that
/// import has no report, so it may not lose a line without a word.
pub(crate) fn skipped_refusal(kind: &str) -> String {
    match kind.strip_prefix(HIDDEN) {
        Some(why) => format!("DXF has hidden content ({why}), which fixture profiles refuse - delete it or show it"),
        None => format!("DXF contains unsupported entity '{kind}' for fixture profiles"),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Off {
    Off,
    Frozen,
}

fn layer_state(layer: &Layer) -> Option<Off> {
    if layer.flags & 1 != 0 {
        Some(Off::Frozen)
    } else if layer.color < 0 {
        Some(Off::Off)
    } else {
        None
    }
}

fn key(layer: &str, off: Off) -> String {
    let word = if off == Off::Frozen { "frozen" } else { "off" };
    format!("{HIDDEN}layer {layer} is {word}")
}

/// What a hidden entity may not leave behind: where the lists ended and the drawing plane.
pub(super) struct Mark {
    primitives: usize,
    curves: usize,
    inserts: usize,
    elevation: Option<f64>,
}

impl State {
    /// Keep the state of a `LAYER` table record. The entities are judged as they are read,
    /// so a hidden layer that is defined after one of them is refused, not ignored.
    pub(super) fn layer(&mut self, layer: &Layer) -> Result<(), DxfError> {
        if let Some(off) = layer_state(layer) {
            if self.doc.summary.entities > 0 {
                return Err(super::types::error("LAYER", "a layer that is off or frozen is defined after the entities"));
            }
            // DXF names ignore case.
            self.hidden_layers.insert(layer.name.to_ascii_uppercase(), off);
        }
        Ok(())
    }

    fn off(&self, layer: &str) -> Option<Off> {
        self.hidden_layers.get(&layer.to_ascii_uppercase()).copied()
    }

    /// The count key when what is on `layer` is not shown.
    pub(super) fn hidden_by_layer(&self, layer: &str) -> Option<String> {
        self.off(layer).map(|off| key(layer, off))
    }

    /// The count key when the entity `record` is hidden by itself or by its own layer.
    pub(super) fn hidden_entity(&self, record: Record<'_>) -> Result<Option<String>, DxfError> {
        if !matches!(record.kind, "LINE" | "ARC" | "CIRCLE" | "LWPOLYLINE" | "POLYLINE" | "SPLINE" | "ELLIPSE" | "INSERT") {
            return Ok(None);
        }
        let layer = record.field(8)?.unwrap_or("0");
        if record.integer(60, 0)? == 1 {
            return Ok(Some(format!("{HIDDEN}invisible on layer {layer}")));
        }
        // A block body is read with `defer_curves`: its layer "0" is the INSERT's layer.
        Ok(match self.off(layer) {
            _ if self.defer_curves && layer == "0" => None,
            Some(Off::Off) if record.kind == "INSERT" => None,
            off => off.map(|off| key(layer, off)),
        })
    }

    pub(super) fn hide(&mut self, key: String) {
        let count = self.doc.summary.skipped.entry(key).or_default();
        // Nested block arrays place many copies; the total must stay a readable summary.
        if *count < self.limits.max_entities {
            *count += 1;
        }
    }

    /// Before a hidden entity is read: its Z sets no drawing plane.
    pub(super) fn mark(&mut self) -> Mark {
        Mark {
            primitives: self.doc.primitives.len(),
            curves: self.curves.len(),
            inserts: self.inserts.len(),
            elevation: self.doc.elevation.take(),
        }
    }

    /// Drop what the hidden entity put down since `mark`.
    pub(super) fn discard(&mut self, mark: &Mark) {
        self.doc.primitives.truncate(mark.primitives);
        self.curves.truncate(mark.curves);
        self.inserts.truncate(mark.inserts);
        self.doc.elevation = mark.elevation;
    }
}
