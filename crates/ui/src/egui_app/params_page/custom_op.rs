//! The operation page of a Custom Op (#7712): what the stored graph holds,
//! and that this build cannot generate it. It edits nothing.
//! Provenance: our own UI over our own parameters; no vendor text.

use super::super::fields::*;
use super::super::heights_page::{op_src, op_tilt};
use super::super::heights_row::{Reading, summary_z};

pub(super) fn fields(ui: &mut Ui, world: &World, params: &OpParams, cx: &Cx<'_>) {
    let tab = cx.tab;
    let OpParams::Custom(op) = params else {
        return;
    };
    if tab == SEC_GEO {
        prop_row(ui, "Stages", |ui| ui.label(op.nodes.len().to_string()));
        prop_row(ui, "Wires", |ui| ui.label(op.wires.len().to_string()));
        hint(ui, "This build stores a custom op but cannot generate it yet.");
    }
    if tab == SEC_HEIGHTS {
        let (z, reading) = summary_z(world, cx.op_ctx.as_deref(), op_src(ui).as_ref(), op_tilt(ui), &op.clearance_z);
        let z = if reading == Reading::World { format!("{z} (world Z)") } else { z };
        prop_row(ui, "Clearance (travel)", |ui| ui.label(z));
    }
}
