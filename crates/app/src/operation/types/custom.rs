//! The Custom Op's stored parameters (#7712): the graph of kernel stages
//! that a user wired, as plain data. A stage, a port and a parameter are
//! named by the stable names of the kernel catalogue (#7710).
//!
//! Provenance: our own design notes (#7712); no vendor material consulted.

use std::collections::BTreeMap;
use std::hash::Hasher;

use serde_json::Value;

use super::height::Height;
use crate::pathkernel::catalogue::{self, StageSpec};

/// The graph format this build stores and reads.
pub const CUSTOM_OP_FORMAT: u32 = 1;

/// One stage block of the graph.
#[derive(Clone, Debug, PartialEq)]
pub struct CustomNode {
    /// The stage's stable name in the kernel catalogue.
    pub stage: String,
    /// The stated parameter values, by parameter port name.
    pub parameters: BTreeMap<String, Value>,
}

/// One wire: an output port of one node to an input port of another.
/// Each end is the node's place in [`CustomOp::nodes`] and a port name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CustomWire {
    pub from: (usize, String),
    pub to: (usize, String),
}

/// The Custom Op's parameters.
#[derive(Clone, Debug, PartialEq)]
pub struct CustomOp {
    /// The travel plane every kind has.
    pub clearance_z: Height,
    pub nodes: Vec<CustomNode>,
    pub wires: Vec<CustomWire>,
}

impl CustomOp {
    /// Structural sanity (no world): every name is known to this build.
    #[must_use]
    pub fn is_sane(&self) -> bool {
        self.refusal().is_none() && self.clearance_z.is_sane()
    }

    /// The first stage, parameter, node or port that this build does not
    /// know, by name. `None` when it can read the whole graph. A graph
    /// that is readable can still be incomplete: Generate refuses it.
    #[must_use]
    pub fn refusal(&self) -> Option<String> {
        for (i, node) in self.nodes.iter().enumerate() {
            let Some(spec) = catalogue::by_name(&node.stage) else {
                return Some(format!("node {i} names an unknown stage '{}'", node.stage));
            };
            if let Some(name) = node.parameters.keys().find(|name| spec.parameter(name).is_none()) {
                return Some(format!("node {i} ({}) has no parameter '{name}'", node.stage));
            }
        }
        self.wires.iter().enumerate().find_map(|(i, wire)| {
            let (from, output) = &wire.from;
            let (to, input) = &wire.to;
            match (self.spec(*from), self.spec(*to)) {
                (None, _) => Some(format!("wire {i} starts at a missing node {from}")),
                (_, None) => Some(format!("wire {i} ends at a missing node {to}")),
                (Some(spec), _) if spec.output(output).is_none() => {
                    Some(format!("wire {i}: node {from} ({}) has no output '{output}'", spec.name()))
                }
                (_, Some(spec)) if spec.input(input).is_none() => {
                    Some(format!("wire {i}: node {to} ({}) has no input '{input}'", spec.name()))
                }
                _ => None,
            }
        })
    }

    fn spec(&self, node: usize) -> Option<&'static StageSpec> {
        self.nodes.get(node).and_then(|n| catalogue::by_name(&n.stage))
    }

    /// The digest bytes of the graph. Every list and text starts with its
    /// length and every value with its type tag, so that two different
    /// graphs never write the same bytes.
    pub(in crate::operation) fn digest_graph(&self, h: &mut impl Hasher) {
        h.write_u32(CUSTOM_OP_FORMAT);
        count(h, self.nodes.len());
        for node in &self.nodes {
            text(h, &node.stage);
            count(h, node.parameters.len());
            for (name, v) in &node.parameters {
                text(h, name);
                value(h, v);
            }
        }
        count(h, self.wires.len());
        for wire in &self.wires {
            for (node, port) in [&wire.from, &wire.to] {
                count(h, *node);
                text(h, port);
            }
        }
    }
}

fn count(h: &mut impl Hasher, n: usize) {
    h.write_u64(n as u64);
}

fn text(h: &mut impl Hasher, s: &str) {
    count(h, s.len());
    h.write(s.as_bytes());
}

fn value(h: &mut impl Hasher, v: &Value) {
    match v {
        Value::Null => h.write_u8(0),
        Value::Bool(b) => {
            h.write_u8(1);
            h.write_u8(u8::from(*b));
        }
        // The number's own text: `1` and `1.0` are two texts in the file.
        Value::Number(n) => {
            h.write_u8(2);
            text(h, &n.to_string());
        }
        Value::String(s) => {
            h.write_u8(3);
            text(h, s);
        }
        Value::Array(items) => {
            h.write_u8(4);
            count(h, items.len());
            for item in items {
                value(h, item);
            }
        }
        Value::Object(map) => {
            h.write_u8(5);
            count(h, map.len());
            let mut keys: Vec<_> = map.iter().collect();
            keys.sort_by_key(|(name, _)| *name);
            for (name, item) in keys {
                text(h, name);
                value(h, item);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Records the bytes a digest writes.
    #[derive(Default)]
    struct Bytes(Vec<u8>);

    impl Hasher for Bytes {
        fn finish(&self) -> u64 {
            0
        }
        fn write(&mut self, bytes: &[u8]) {
            self.0.extend_from_slice(bytes);
        }
    }

    fn node(stage: &str, parameters: Value) -> CustomNode {
        let Value::Object(map) = parameters else { panic!("parameters are an object") };
        CustomNode { stage: stage.into(), parameters: map.into_iter().collect() }
    }

    fn graph(nodes: Vec<CustomNode>, wires: Vec<CustomWire>) -> CustomOp {
        CustomOp { clearance_z: Height::fixed(25.0), nodes, wires }
    }

    fn bytes(op: &CustomOp) -> Vec<u8> {
        let mut h = Bytes::default();
        op.digest_graph(&mut h);
        h.0
    }

    #[test]
    fn different_graphs_write_different_digest_bytes() {
        let wire = |from: usize, to: usize| CustomWire { from: (from, "region".into()), to: (to, "region".into()) };
        let two = || vec![node("Region", json!({})), node("Boundary", json!({}))];
        let graphs = [
            graph(vec![], vec![]),
            graph(two(), vec![]),
            graph(two(), vec![wire(0, 1)]),
            graph(two(), vec![wire(1, 0)]),
            graph(vec![node("RegionBoundary", json!({}))], vec![]),
            graph(vec![node("Region", json!({"leave": 1}))], vec![]),
            graph(vec![node("Region", json!({"leave": 1.0}))], vec![]),
            graph(vec![node("Region", json!({"leave": "1"}))], vec![]),
            graph(vec![node("Region", json!({"leave": [1, 2]}))], vec![]),
            graph(vec![node("Region", json!({"leave": [[1], 2]}))], vec![]),
            graph(vec![node("Region", json!({"leave": 1, "plane": 2}))], vec![]),
            graph(vec![node("Region", json!({"leave": 2, "plane": 1}))], vec![]),
        ];
        for (i, a) in graphs.iter().enumerate() {
            assert_eq!(bytes(a), bytes(&a.clone()));
            for b in &graphs[i + 1..] {
                assert_ne!(bytes(a), bytes(b), "{a:?} against {b:?}");
            }
        }
    }
}
