//! Where the program makes a hole (#4889): the places of the copies of an
//! operation in a pattern folder, and at which places each drill ahead of it
//! drills. The path of an operation is planned one time, and the post writes it
//! at each copy, so what stands or is drilled must be read at each of them. A
//! suppressed operation drills nothing, a probe that sets the work offset moves all that was cut before it, a drill in the same folder drills each
//! copy before the operation cuts it, and what cannot be read counts for nothing.
//!
//! Provenance: our own document model of the pattern folders (#3012).

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::pilots::{DrillAhead, drills_by_name};
use crate::operation::{OpParams, OpType};
use crate::pattern_folder::{enabled_offsets, folder_of_member};
use crate::{active_program, model, setup};

/// The most reads (copies of the operation, times copies of a drill) for one hole. Over it nothing is credited.
const MOST: usize = 20_000;

/// A drill ahead with the shifts of its copies; none for one in the folder of the operation, which drills the place of each
/// copy before it is cut.
#[derive(Debug, Clone)]
pub struct PlacedDrill {
    pub drill: DrillAhead,
    pub at: Option<Vec<[f64; 3]>>,
}

/// The shifts at which one operation is posted, and the drills ahead of it. The default is one place and no drill.
#[derive(Debug, Clone, Default)]
pub struct Placed {
    copies: Vec<[f64; 3]>,
    drills: Vec<PlacedDrill>,
    /// A probe ahead sets the work offset after an operation cut: the control moves the zero, so no cut before it has a place
    /// that is known.
    moved: bool,
}

/// The active folder of `name` with the shifts of its enabled copies; none for an operation that posts at its own place.
fn folder(world: &World, name: &str) -> Option<(String, Vec<[f64; 3]>)> {
    let (key, def) = folder_of_member(world, name).filter(|(_, def)| !def.suppressed)?;
    Some((key, enabled_offsets(&def).into_iter().map(|(_, o)| o).collect()))
}

fn suppressed(world: &World, name: &str) -> bool {
    model::find_by_name(world, name).is_some_and(|e| active_program::is_suppressed(world, &e))
}

/// The operations of the setup that stand before the last probe ahead of `name` that sets a work offset.
fn before_probe(world: &World, name: &str, op_setup: Option<&str>) -> Vec<String> {
    let here = setup::effective(world, op_setup);
    let mut seen = Vec::new();
    let mut out = Vec::new();
    for (n, e) in setup::operation_order(world).into_iter().take_while(|(n, _)| n != name) {
        let Some(op) = model::operation_of(world, &e).filter(|op| !op.suppressed && setup::effective(world, op.setup.as_deref()) == here) else { continue };
        if matches!(op.params, OpParams::Probe { set_wcs: Some(_), .. }) {
            out.clone_from(&seen);
        } else {
            seen.push(n);
        }
    }
    out
}

impl Placed {
    /// The places of `name` and of the drills ahead of it in its setup.
    #[must_use]
    pub fn of(world: &World, name: &str, setup: Option<&str>) -> Self {
        let own = folder(world, name);
        let at = |drill: &str| match (folder(world, drill), &own) {
            (Some((a, _)), Some((b, _))) if a == *b => None,
            (Some((_, shifts)), _) => Some(shifts),
            (None, _) => Some(vec![[0.0; 3]]),
        };
        let before = before_probe(world, name, setup);
        let mut drills = Vec::new();
        for (n, mut drill) in drills_by_name(world, name, setup) {
            if suppressed(world, &n) || before.contains(&n) {
                continue;
            }
            // A move with a pose of its own is not along the axis of an upright hole.
            drill.moves.retain(|m| m.axis.is_none() && m.rotary.is_none());
            drills.push(PlacedDrill { at: at(&n), drill });
        }
        Self { copies: own.map(|(_, shifts)| shifts).unwrap_or_default(), drills, moved: !before.is_empty() }
    }

    /// The shifts of the operation: its own place where it has no folder, or where each copy is off.
    #[must_use]
    pub fn copies(&self) -> &[[f64; 3]] {
        const HERE: &[[f64; 3]] = &[[0.0; 3]];
        if self.copies.is_empty() { HERE } else { &self.copies }
    }

    /// The operation is posted at its own place only, and what was cut before it stands where it was planned.
    #[must_use]
    pub fn alone(&self) -> bool {
        !self.moved && self.copies().iter().all(|o| *o == [0.0; 3])
    }

    /// The radius that is open at each copy of a place, by `read(drill, shift)`: the radius that the drill opened at the
    /// place moved by `shift`. The smallest of all copies counts.
    pub fn open(&self, read: impl Fn(&DrillAhead, [f64; 3]) -> Option<f64>) -> f64 {
        let reads: usize = self.drills.iter().map(|d| d.at.as_ref().map_or(1, Vec::len)).sum();
        if reads.saturating_mul(self.copies().len()) > MOST {
            return 0.0;
        }
        let at = |o: &[f64; 3]| {
            let one = |d: &PlacedDrill| match &d.at {
                None => read(&d.drill, [0.0; 3]),
                Some(shifts) => shifts.iter().filter_map(|s| read(&d.drill, [o[0] - s[0], o[1] - s[1], 0.0])).reduce(f64::max),
            };
            self.drills.iter().filter_map(one).fold(0.0, f64::max)
        };
        self.copies().iter().map(at).fold(f64::INFINITY, f64::min)
    }

    /// The highest that `read(shift)` gives at the copies, or `raw` where they cannot be read.
    pub fn highest(&self, raw: f64, mut read: impl FnMut([f64; 3]) -> f64) -> f64 {
        if self.moved || self.copies().len() > 256 {
            return raw;
        }
        self.copies().iter().map(|o| read(*o)).fold(f64::NEG_INFINITY, f64::max)
    }
}

/// The places into a stamp: a path that was planned for other copies, or for a drill that the program does not drill now,
/// is out of date.
pub(crate) fn write(world: &World, name: &str, op_setup: Option<&str>, h: &mut std::hash::DefaultHasher) {
    let hash = |shifts: Option<&[[f64; 3]]>, h: &mut std::hash::DefaultHasher| {
        let shifts = shifts.unwrap_or_default();
        h.write_usize(shifts.len());
        shifts.iter().flatten().for_each(|v| h.write_u64(v.to_bits()));
    };
    let own = folder(world, name);
    hash(own.as_ref().map(|(_, shifts)| shifts.as_slice()), h);
    h.write_usize(before_probe(world, name, op_setup).len());
    let mut put = |shifts: Option<Vec<[f64; 3]>>| hash(shifts.as_deref(), h);
    let here = setup::effective(world, op_setup);
    for (n, e) in setup::operation_order(world).iter().take_while(|(n, _)| n != name) {
        let Some(op) = model::operation_of(world, e).filter(|op| op.params.kind() == OpType::Drill && !op.suppressed) else { continue };
        if setup::effective(world, op.setup.as_deref()) != here {
            continue;
        }
        let its = folder(world, n);
        let same = its.as_ref().zip(own.as_ref()).is_some_and(|(a, b)| a.0 == b.0);
        put(if same { Some(vec![[f64::MAX; 3]]) } else { its.map(|(_, shifts)| shifts) });
    }
}
