//! #9295: how high the opening of a Drill operation with a stated chip-break retract may go on the
//! machine that its setup mounts. The generator goes up to 1 mm over the R plane there and back
//! (`motion::drilling::chip_break`, law 5). `main` posts the same operation with no retract stated
//! without that height, so the height stays inside the two Z limits that the machine check holds a
//! program to (`machine::check_ops`): the end of the travel, and the length of the slide, which
//! the whole program of the setup must fit on, tool lengths included.
//!
//! The machine can also be mounted or changed after the path was generated, and another operation
//! can reach lower later. Then the path may go higher than the machine does. The check refuses it,
//! and [`outgrown`] says that this height is the reason and names the way out: a new path where one
//! fits, else the R plane or the retract. The operation is not marked out of date: a room that does
//! not matter to the path would mark it too.
//!
//! Provenance: CamCraft's own machine check; no vendor material.

use crate::cl::{MoveKind, Toolpath};
use crate::drilling::{height_over_r, too_little_over_r, ZRoom};
use crate::machine::{kind, Kind, Machine};
use crate::operation::OpParams;
use crate::schema::Operation;
use crate::{active_program, model, setup, tool_body, units};
use camcraft_post::machine::Extent;
use flecs_ecs::prelude::World;

fn stated(op: &Operation) -> bool {
    matches!(&op.params, OpParams::Drill { chip_break, .. } if chip_break.stated())
}

/// The room of `op`, named `name`, in world Z. `ceiling` is the highest tip Z of the travel. The
/// other operations of the setup count with the path that they have now. It can be out of date, so
/// the generator refuses nothing for the slide.
pub(crate) fn of(world: &World, op: &Operation, name: &str, machine: Option<&Machine>, ceiling: Option<f64>) -> ZRoom {
    let Some(slide) = machine.filter(|_| stated(op)).and_then(|m| m.axis(2)).and_then(|z| z.stroke) else {
        return ZRoom { top: ceiling, ..ZRoom::default() };
    };
    // The gauge line over the tip, as the machine check measures it.
    let length = |tool: &str| -> Option<f64> {
        let e = model::find_by_name(world, tool)?;
        let t = tool_body::judged(world, &e, model::tool_of(world, &e)?).ok()?.0;
        Some(t.flute_len + t.shank_len + t.holder_len)
    };
    let mut others = Extent::new();
    let here = setup::effective(world, op.setup.as_deref());
    for (other, e) in active_program::membership(world).active {
        let Some(o) = model::operation_of(world, &e).filter(|o| other != name && setup::effective(world, o.setup.as_deref()) == here) else { continue };
        if let (Some(cache), Some(l)) = (model::toolpath_of(world, &e), length(&o.tool)) {
            others.add_path(&cache.path, &o.tool, l);
        }
    }
    let others = others.least(2).zip(length(&op.tool)).map(|(low, own)| low + slide - own);
    ZRoom { top: ceiling, slide: Some(slide), others }
}

/// The finding at an operation whose `path` opens higher over R than `machine` has room for, where
/// `main`'s path, which has no such height, fits: what to do. `origin` is the work offset's origin.
pub(crate) fn outgrown(world: &World, op: &Operation, name: &str, machine: &Machine, origin: [f64; 3], path: &Toolpath) -> Option<String> {
    let [down, up, back, ..] = path.moves.as_slice() else { return None };
    // A lathe takes no stated retract at all: the post says that, and a new path is no way out.
    if !stated(op) || kind(Some(machine)) == Kind::Lathe || [down, up, back].iter().any(|m| m.kind != MoveKind::Rapid) {
        return None;
    }
    let ceiling = machine.axis(2).and_then(|z| z.program_travel()).map(|(lo, hi)| origin[2] + lo.max(hi));
    let low = path.moves.iter().map(|m| m.to.z).fold(f64::INFINITY, f64::min);
    let end = of(world, op, name, Some(machine), ceiling).on_both(low);
    let (start, r) = (down.from.z, down.to.z);
    if start.max(r) > end + 1e-6 || up.to.z <= end + 1e-6 {
        return None;
    }
    let unit = units::of(world);
    // The name that the user reads in the list of operations.
    let label = model::find_by_name(world, name).map_or_else(|| name.to_owned(), |e| model::operation_label(world, name, &e));
    Some(if height_over_r(start, r, end, unit).is_some() {
        format!(
            "{label}: the path was generated for more room over the R plane than this machine has now (the short rapid over the \
             first hole that a stated chip-break retract opens with) - generate {label} again"
        )
    } else {
        let [least, free] = too_little_over_r(end - r, unit);
        format!(
            "{label}: a stated chip-break retract opens with a rapid of at least {least} over the R plane (Top Z), and this machine has \
             {free} left over it in Z - lower the R plane, or clear the chip-break retract"
        )
    })
}
