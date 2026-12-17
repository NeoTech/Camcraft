//! Setup-sheet lines for an operation with pre-drilled entry (#1449): the
//! operator is told to make the entry holes before the operation runs,
//! with each position the current toolpath plunges down, the level it
//! reaches there, and the operation, tool and diameter of the opening
//! at that position.
//!
//! The sheet decides nothing about a hole. It reads two cached paths and
//! prints where they agree: an entry is a straight feed descent of this
//! operation at the XY of a drilled or milled hole
//! ahead of it in the same setup. The proof that the hole is open stays
//! with the generator (`operation::predrilled_entry`); a toolpath that
//! is not current gives no position at all, said by name, never a guess.
//!
//! Provenance: the shop practice of drilling a start hole and plunging
//! the end mill down it (machine-tool handbooks: pocket milling entry
//! methods); the wording and layout are our own. No vendor material
//! consulted.

use flecs_ecs::prelude::{Entity, World};

use super::mm;
use crate::cl::{Move, MoveKind};
use crate::model;
use crate::operation::{self, OpParams, OpStatus};
use crate::setup;

/// Two XY positions closer than this (mm) are the same hole - the
/// distance the generator's own proof reads two descents as one hole by.
const SAME_HOLE: f64 = 1e-3;

/// One straight descent position: its XY and the lowest Z reached there.
struct Descent {
    x: f64,
    y: f64,
    z: f64,
}

/// A starter hole, including the tool and the cut depth at its centre.
struct Starter {
    x: f64,
    y: f64,
    diameter: f64,
    floor: f64,
    milled: bool,
    by: String,
    tool: String,
}

fn same(ax: f64, ay: f64, bx: f64, by: f64) -> bool {
    (ax - bx).hypot(ay - by) <= SAME_HOLE
}

/// The straight feed descents of a path, one per XY, the deepest Z kept.
/// A rapid is not counted: it cuts nothing and enters nothing.
fn descents(moves: &[Move]) -> Vec<Descent> {
    let mut out: Vec<Descent> = Vec::new();
    for m in moves
        .iter()
        .filter(|m| m.kind != MoveKind::Rapid && m.arc.is_none())
    {
        let finite = [m.from.x, m.from.y, m.from.z, m.to.x, m.to.y, m.to.z]
            .iter()
            .all(|v| v.is_finite());
        let vertical = (m.to.x - m.from.x).hypot(m.to.y - m.from.y) <= 1e-9;
        if !(finite && vertical && m.to.z < m.from.z) {
            continue;
        }
        match out.iter_mut().find(|d| same(d.x, d.y, m.to.x, m.to.y)) {
            Some(d) => d.z = d.z.min(m.to.z),
            None => out.push(Descent {
                x: m.to.x,
                y: m.to.y,
                z: m.to.z,
            }),
        }
    }
    out
}

/// Keep the depths distinct. A wide counterbore must not take credit for
/// a deeper entry served by a smaller hole.
fn starters(world: &World, name: &str, target: Option<&String>, need: f64) -> Vec<Starter> {
    let mut out = Vec::new();
    let drills: Vec<_> =
        crate::rest::named_drills_ahead(world, name, target.map(String::as_str)).collect();
    let mills = crate::rest::milled_ahead(world, name, target.map(String::as_str));
    for (n, e) in setup::operation_order(world) {
        if n == name {
            break;
        }
        let Some(op) = model::operation_of(world, &e) else {
            continue;
        };
        if setup::effective(world, op.setup.as_deref()).as_ref() != target {
            continue;
        }
        let by = model::operation_label(world, &n, &e);
        let mut add = |x, y, floor, diameter, milled| {
            out.push(Starter {
                x,
                y,
                floor,
                diameter,
                milled,
                by: by.clone(),
                tool: op.tool.clone(),
            });
        };
        if let Some(mill) = mills.iter().find(|m| m.name == n) {
            for h in operation::milled_holes::opened(std::slice::from_ref(mill)) {
                add(h.at.x, h.at.y, h.tip, h.radius * 2.0, true);
            }
        } else if let Some((_, drill)) = drills.iter().find(|(source, _)| source == &n) {
            let cone = drill.cone.unwrap_or(0.0).max(0.0);
            for d in descents(&drill.moves) {
                add(d.x, d.y, d.z + need * cone, drill.radius * 2.0, false);
            }
        }
    }
    out
}

/// The pre-drilled entry lines under one operation row. Silent unless the
/// operation asks for pre-drilled entry (`links.approach.predrilled`) -
/// the kinds that may ask are gated where the parameter is checked, not
/// here.
pub(super) fn render_predrilled(
    world: &World,
    name: &str,
    entity: &Entity,
    target: Option<&String>,
    params: &OpParams,
    out: &mut String,
) {
    if !params.links().is_some_and(|l| l.approach.predrilled) {
        return;
    }
    let current = (operation::status_of(world, entity) == OpStatus::Ok)
        .then(|| model::toolpath_of(world, entity))
        .flatten();
    let Some(path) = current else {
        out.push_str(
            "      PRE-DRILLED ENTRY: make the entry holes before this operation runs\n      ! the entry positions are not known - the toolpath is not current; generate the operation\n",
        );
        return;
    };
    let need = model::operation_of(world, entity)
        .and_then(|op| model::find_by_name(world, &op.tool))
        .and_then(|t| model::tool_of(world, &t))
        .map_or(f64::INFINITY, |t| {
            t.diameter * 0.5 + operation::ENTRY_CLEARANCE
        });
    let holes = starters(world, name, target, need);
    let entries: Vec<(Descent, &Starter)> = descents(&path.path.moves)
        .into_iter()
        .filter_map(|d| {
            holes
                .iter()
                .filter(|h| {
                    same(h.x, h.y, d.x, d.y)
                        && h.diameter * 0.5 >= need - 1e-9
                        && h.floor <= d.z + 1e-6
                })
                .max_by(|a, b| a.diameter.total_cmp(&b.diameter))
                .map(|h| (d, h))
        })
        .collect();
    if entries.is_empty() {
        out.push_str(
            "      PRE-DRILLED ENTRY: asked, but the toolpath goes down no drilled or milled hole - the entry of the operation stands\n",
        );
        return;
    }
    let action = if entries.iter().any(|(_, h)| h.milled) {
        "make"
    } else {
        "drill"
    };
    out.push_str(&format!("      PRE-DRILLED ENTRY: {action} these holes before this operation runs - the tool plunges down them\n"));
    for (i, (d, h)) in entries.iter().enumerate() {
        out.push_str(&format!(
            "      entry {:>2}  X {}  Y {}  to Z {}  hole D {} by {} ({})\n",
            i + 1,
            mm(d.x),
            mm(d.y),
            mm(d.z),
            mm(h.diameter),
            h.by,
            h.tool,
        ));
    }
}
