//! The scoped salt of #10506. The rapid law now reads the peak or ridge that a sharp point
//! cone (`Drill`, `SpotDrill`, sharp `Taper`) leaves between its passes (`verify::peak`). A cache
//! made before under the stock top can hold a rapid through such a ridge with a clean verdict, so
//! it reads `Stale` once and cannot post before it is generated again. Every flat, ball, bull-nose
//! and form tool, every flat-bottom drill or non-sharp taper, the undercut/rotary/radial/lathe
//! modes, own-law operations, and operations wholly at or above the stock top keep their stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, mirroring `stamp_9658`); no
//! vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::{OpParams, SrcRef};
use crate::model;
use crate::tools::ToolKind;
use crate::verify::Mode;

/// The kinds that `generate` judges by a law of their own.
fn own_law(params: &OpParams) -> bool {
    matches!(
        params,
        OpParams::Probe { .. }
            | OpParams::PlasmaProfile(_)
            | OpParams::WaterjetProfile(_)
            | OpParams::LaserProfile(_)
            | OpParams::CenterPunch(_)
            | OpParams::WireContour(_)
            | OpParams::SinkerBurn(_)
            | OpParams::SinkerSideBurn(_)
    )
}

/// Whether this op's rapid/rest verdict can change under #10506.
fn applies(world: &World, tool_name: &str, setup: Option<&str>, src: &SrcRef, params: &OpParams) -> bool {
    let pointed = model::find_by_name(world, tool_name)
        .and_then(|e| model::tool_of(world, &e))
        .is_some_and(|t| {
            matches!(t.kind, ToolKind::Drill | ToolKind::Taper | ToolKind::SpotDrill)
                && !t.is_flat_drill()
                && t.tip_form.is_sharp()
        });
    if !pointed || matches!(params.kind().info().mode, Mode::Radial | Mode::Rotary | Mode::Revolve | Mode::Undercut) || own_law(params) {
        return false;
    }
    let excess = super::material::judged_excess(world, setup, src).max(0.0);
    !super::stamp_9001::lowest_and_top(world, setup, src, params).is_some_and(|(low, top)| low - excess >= top)
}

/// Write the #10506 salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(
    world: &World,
    tool_name: &str,
    setup: Option<&str>,
    src: &SrcRef,
    params: &OpParams,
    h: &mut std::hash::DefaultHasher,
) {
    if !skip_salt() && applies(world, tool_name, setup, src, params) {
        h.write(b"pointed-end-peak-10506");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the #10506 salt did.
    pub(in crate::operation) static SKIP_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, History, SetStock};
    use crate::operation::{Height, OpType, current_stamp, seed_params};
    use crate::schema::Location;
    use crate::stock::StockShape;
    use crate::tools::{TaperTip, Tool};

    fn world() -> World {
        let world = crate::world::new_world();
        let mut h = History::default();
        let base = crate::tools::catalog().into_iter().find(|(n, _)| *n == "CM-0600-90").map(|(_, t)| t).expect("chamfer");
        let sharp = Tool { diameter: 10.0, tip_angle: 90.0, tip_form: TaperTip::Sharp, flute_len: 20.0, shank_d: 10.0, ..base.clone() };
        let ball_tip = Tool { diameter: 10.0, tip_angle: 90.0, tip_form: TaperTip::Ball, corner_r: 1.0, flute_len: 20.0, shank_d: 10.0, ..base.clone() };
        let flat_drill = Tool { kind: ToolKind::Drill, diameter: 10.0, tip_angle: 180.0, tip_form: TaperTip::Sharp, flute_len: 20.0, shank_d: 10.0, ..base.clone() };
        let end_mill = Tool { kind: ToolKind::EndMill, diameter: 10.0, corner_r: 0.0, tip_angle: 0.0, flute_len: 20.0, shank_d: 10.0, ..base };
        h.execute(&world, AddTool::new(&world, "SHARP90", sharp).expect("sharp"));
        h.execute(&world, AddTool::new(&world, "BALLTIP", ball_tip).expect("ball_tip"));
        h.execute(&world, AddTool::new(&world, "FLATDRILL", flat_drill).expect("flat_drill"));
        h.execute(&world, AddTool::new(&world, "FLAT10", end_mill).expect("flat"));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 10.0 }, Location::default()).expect("stock"));
        world
    }

    fn as_before<T>(f: impl FnOnce() -> T) -> T {
        SKIP_SALT.with(|c| c.set(true));
        let out = f();
        SKIP_SALT.with(|c| c.set(false));
        out
    }

    fn trace(top: f64, bottom: f64) -> OpParams {
        let mut p = seed_params(OpType::Trace.ordinal());
        if let OpParams::Trace { clearance_z, top_z, bottom_z, .. } = &mut p {
            *clearance_z = Height::fixed(20.0);
            *top_z = Height::fixed(top);
            *bottom_z = Height::fixed(bottom);
        }
        p
    }

    #[test]
    fn only_a_sharp_pointed_tool_under_the_stock_top_moves_its_stamp() {
        let w = world();
        let p = trace(7.0, 4.0);
        let moved = |tool: &str, params: &OpParams| {
            let now = current_stamp(&w, tool, &SrcRef::Stock, params, "T1", None).expect("now");
            let old = as_before(|| current_stamp(&w, tool, &SrcRef::Stock, params, "T1", None).expect("old"));
            now != old
        };
        assert!(moved("SHARP90", &p), "sharp 90 deg taper under stock top must move its stamp");
        assert!(!moved("BALLTIP", &p), "non-sharp taper keeps its stamp");
        assert!(!moved("FLATDRILL", &p), "flat-bottom drill keeps its stamp");
        assert!(!moved("FLAT10", &p), "flat end mill keeps its stamp");
        assert!(!moved("SHARP90", &trace(12.0, 11.0)), "op wholly above stock top keeps its stamp");
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_10506::write(world, tool_name, setup, src, params, &mut h)"), "stamp_full must call stamp_10506");
    }
}
