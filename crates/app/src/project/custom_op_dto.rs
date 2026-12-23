//! The Custom Op's file mirror and its conditional project file step
//! (#7712). Own design note: the conditional-step pattern of
//! `contour_tab_version.rs`; the names are ours.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};

use super::contour_tab_version::CONTOUR_TAB_PROJECT_VERSION;
use super::{EntityDto, HeightDto, PROJECT_VERSION, ParamsDto, ProjectError, ProjectFile};
use crate::operation::{CUSTOM_OP_FORMAT, CustomNode, CustomOp, CustomWire, Height, OpType};

/// v105 (#7712), conditional: the file holds a Custom Op. An older reader
/// must refuse the file by its version. A file without a Custom Op keeps
/// the version it had. A v105 file has the current PROJECT_VERSION shape
/// plus the `custom` kind, and may also hold the records of every earlier
/// conditional step.
pub const CUSTOM_OP_PROJECT_VERSION: u32 = 105;
const _: () = assert!(
    CUSTOM_OP_PROJECT_VERSION > CONTOUR_TAB_PROJECT_VERSION,
    "the custom op step of #7712 must stand above every other conditional step"
);
// v105 is not the next ladder number. If PROJECT_VERSION moves, a v105 file
// (the v88 shape plus the kind) would read as the new version and skip its
// migrations. Stop the build so that a person maps v105 again.
const _: () = assert!(
    PROJECT_VERSION == 88,
    "v105 (#7712) reads as the v88 shape: map the custom op step again when PROJECT_VERSION moves"
);

/// The payload of a Custom Op: its own format version beside the graph. A
/// payload read from a file stays raw until [`CustomOpDto::read`] knows its
/// version, so a payload of a later format can still be refused by number.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct CustomOpDto {
    #[serde(default)]
    version: Value,
    #[serde(flatten)]
    payload: Payload,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(untagged)]
enum Payload {
    Graph(GraphDto),
    Raw(Map<String, Value>),
}

impl<'de> Deserialize<'de> for Payload {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Map::deserialize(d).map(Payload::Raw)
    }
}

/// The payload of format 1.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
struct GraphDto {
    clearance_z: HeightDto,
    nodes: Vec<NodeDto>,
    wires: Vec<WireDto>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
struct NodeDto {
    stage: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    parameters: BTreeMap<String, Value>,
}

/// Each end is the node's place in `nodes` and a port name.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
struct WireDto {
    from: (usize, String),
    to: (usize, String),
}

impl CustomOpDto {
    pub(super) fn from_op(p: &CustomOp) -> Self {
        let node = |n: &CustomNode| NodeDto { stage: n.stage.clone(), parameters: n.parameters.clone() };
        let wire = |w: &CustomWire| WireDto { from: w.from.clone(), to: w.to.clone() };
        CustomOpDto {
            version: CUSTOM_OP_FORMAT.into(),
            payload: Payload::Graph(GraphDto {
                clearance_z: p.clearance_z.into(),
                nodes: p.nodes.iter().map(node).collect(),
                wires: p.wires.iter().map(wire).collect(),
            }),
        }
    }

    /// The operation, or why this build cannot read the payload. The
    /// version is judged first: the keys of another format mean nothing here.
    fn read(&self) -> Result<CustomOp, String> {
        let kind = OpType::Custom;
        let version = match &self.version {
            Value::Null => return Err(format!("its {kind} payload states no version")),
            v => v,
        };
        let cannot = format!("this build cannot read its {kind} payload, version {version}");
        if version.as_u64() != Some(u64::from(CUSTOM_OP_FORMAT)) {
            return Err(format!("{cannot} (this build reads version {CUSTOM_OP_FORMAT})"));
        }
        let graph = match &self.payload {
            Payload::Graph(graph) => graph.clone(),
            Payload::Raw(map) => {
                serde_json::from_value(Value::Object(map.clone())).map_err(|e| format!("{cannot}: {e}"))?
            }
        };
        let op = CustomOp {
            clearance_z: graph.clearance_z.into(),
            nodes: graph.nodes.into_iter().map(|n| CustomNode { stage: n.stage, parameters: n.parameters }).collect(),
            wires: graph.wires.into_iter().map(|w| CustomWire { from: w.from, to: w.to }).collect(),
        };
        match op.refusal() {
            Some(why) => Err(format!("{cannot}: {why}")),
            None => Ok(op),
        }
    }

    /// The operation for a caller that cannot refuse. [`settle`] refuses an
    /// unreadable payload of a file before this runs; any other caller gets
    /// an operation that `OpParams::is_sane` refuses.
    pub(super) fn to_op(&self) -> CustomOp {
        self.read().unwrap_or_else(|why| {
            tracing::error!("{why}");
            CustomOp { clearance_z: Height::fixed(f64::NAN), nodes: Vec::new(), wires: Vec::new() }
        })
    }
}

/// The newer of `prev` and the v105 step: the last link of
/// `NEWEST_PROJECT_VERSION` (`file.rs`).
pub(super) const fn newest_with(prev: u32) -> u32 {
    if CUSTOM_OP_PROJECT_VERSION > prev { CUSTOM_OP_PROJECT_VERSION } else { prev }
}

/// The version a save writes: `below` (the version of every other step),
/// or v105 when the file holds a Custom Op.
pub(super) fn written(below: u32, entities: &[EntityDto]) -> u32 {
    let mut ops = entities.iter().filter_map(|entity| entity.operation.as_ref());
    if ops.any(|op| matches!(op.params, ParamsDto::Custom(_))) { below.max(CUSTOM_OP_PROJECT_VERSION) } else { below }
}

/// Refuses a file with a Custom Op payload that this build cannot read, by
/// operation, kind and version, before any world write. A later payload
/// format converts its older ones here. A v105 file then reads as the
/// current project shape; each other version passes through.
pub(super) fn settle(file: &mut ProjectFile) -> Result<(), ProjectError> {
    for entity in &file.entities {
        let Some(operation) = &entity.operation else { continue };
        if let ParamsDto::Custom(dto) = &operation.params {
            dto.read().map_err(|why| ProjectError::UnsupportedOperation { operation: entity.name.clone(), why })?;
        }
    }
    if file.version == CUSTOM_OP_PROJECT_VERSION && CUSTOM_OP_PROJECT_VERSION > PROJECT_VERSION {
        file.version = PROJECT_VERSION;
    }
    Ok(())
}
