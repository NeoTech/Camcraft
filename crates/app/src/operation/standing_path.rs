//! The paths of a setup against the stock that stands beside its own block
//! (#9175).
//!
//! A setup with "Its own stock" in the same hold is entered by a clip: inside
//! its block nothing stands above the block's top, and outside it the stock of
//! the setups before stands to its old height. The laws of generation read the
//! own block only. So a rapid beside the block could go into 40 mm of stock,
//! and the post said nothing.
//!
//! ## The laws here
//!
//! - **Read at each post**, against the paths as they are cached, so a path of
//!   an older file is read too. No stamp changes.
//! - **By columns, with the own cuts.** The operations of the setup cut the
//!   standing stock in program order, move by move, with the atom of the
//!   program sim: each pass of a counterbore, the core of a thread. A move is judged against what the moves before it left.
//! - **A rapid** may take nothing away, and a probe only in the touch itself.
//! - **A feed** may take away stock up to the top that the operation (or the
//!   setup's own block) states. Stock above that is not in its plan.
//! - **The shank and the holder** may touch no column that stands.
//! - **A setup that takes what a clipped setup leaves** is judged too, against
//!   the block that its stock begins on ([`super::standing_way`]).
//! - **What cannot be read is held by name**: a tilted tool that comes to a
//!   standing column, a rotary path below the top of the standing stock, and
//!   standing stock that no carry can give.
//!
//! Not judged here: turning operations and a stock that turning left (the
//! program sim names both as not judged), and jets, torches, wires and sinker
//! electrodes.
//!
//! Provenance: our own design (`docs/decisions/9175-standing-stock-path.md`)
//! over the column model of the program sim; no vendor material consulted.

use flecs_ecs::prelude::{Entity, World};

use crate::cl::{Move, MoveKind};
use crate::model;
use super::standing_way::{own_block, uncut_where_unread};
use crate::stock_sim::{Backend, Cut, Planned, Rim, RimPass, RimTool, cut_of, plan_ops};
use camcraft_tools::holder_profile::HolderBand;

/// Two heights nearer than this are one height.
const TOL: f64 = 1e-3;

/// The way out that each refusal ends with.
const WAY_OUT: &str = "raise the clearance above that stock, let the setup take what the setup before it leaves, or make its own stock cover it";

/// The refusals of the program: at most one for each operation.
#[must_use]
pub fn problems(world: &World) -> Vec<String> {
    let Ok(ops) = crate::posting::program_ops(world) else {
        return Vec::new(); // program_ops' own refusal holds the post
    };
    let setup_of = |e: &Entity| crate::program_entry::effective_setup(world, e);
    let mut out = Vec::new();
    let mut start = 0;
    while start < ops.len() {
        let setup = setup_of(&ops[start].1);
        let end = ops[start..].iter().position(|(_, e)| setup_of(e) != setup).map_or(ops.len(), |n| start + n);
        if start > 0 || setup.is_some() {
            // The columns of the program sim, whichever engine the thread runs.
            crate::stock_sim::with_carry_engine(Backend::Column, || {
                of_setup(world, &ops[..start], &ops[start..end], setup.as_deref(), &mut out);
            });
        }
        start = end;
    }
    out
}

fn of_setup(world: &World, before: &[(String, Entity)], ops: &[(String, Entity)], setup: Option<&str>, out: &mut Vec<String>) {
    use crate::machine::Kind;
    if !matches!(crate::part_in_spindle::work_kind(world, setup), Kind::Mill | Kind::MillTurn) {
        return;
    }
    let Some((first, _)) = ops.first() else { return };
    if let Some((name, _)) = ops.iter().find(|op| judged(world, op))
        && let Some(why) = setup.and_then(|s| crate::transfer_carry::returned_to(world, s, false))
    {
        out.push(format!("operation {name}: the stock beside this setup's own stock cannot be read: {why}"));
        return;
    }
    let standing = match crate::rest::standing_stock(world, first, setup) {
        Ok(None) => return,
        Ok(Some(grid)) => grid,
        // The sim refuses the clip (a block from a model) or a cut before it.
        // What it cannot cut stands: more stock, never less.
        Err(why) => match uncut_where_unread(world, before, setup) {
            Ok(None) => return,
            Ok(Some(grid)) => grid,
            Err(also) => {
                out.push(format!("operation {first}: the stock that the setup before leaves beside this setup's own stock cannot be read ({why}; {also}) - {WAY_OUT}"));
                return;
            }
        },
    };
    let radius = ops.iter().filter_map(|(_, e)| tool_radius(world, e)).fold(f64::INFINITY, f64::min);
    let rim = own_block(world, before, setup, &standing, radius).and_then(|(own, top)| Rim::new(&standing, own, top, radius).map_err(|e| e.to_string()));
    let mut rim = match rim {
        Ok(Some(rim)) => rim,
        Ok(None) => return,
        Err(why) => {
            out.push(format!("operation {first}: the stock beside this setup's own stock cannot be judged ({why}) - {WAY_OUT}"));
            return;
        }
    };
    for (name, e) in ops {
        if let Some(why) = of_operation(world, name, e, setup, &mut rim) {
            out.push(format!("operation {name}: {why} - {WAY_OUT}"));
        }
    }
}

/// The passes that the program sim cuts for one operation, over the tip at
/// `tip`; none for an undercut, which cuts no column.
fn passes_of(planned: &[Planned], tip: f64) -> Vec<RimPass> {
    let cuts = planned.iter().filter(|p| p.undercut.is_none());
    cuts.map(|p| {
        let up = p.moves.first().map_or(0.0, |m| m.from.z - tip);
        RimPass { radius: p.radius, up, ball: p.ball, cone: p.cone, corner: p.corner, drill: p.drill }
    })
    .collect()
}

fn tool_radius(world: &World, e: &Entity) -> Option<f64> {
    let op = model::operation_of(world, e)?;
    let tool = model::tool_of(world, &model::find_by_name(world, &op.tool)?)?;
    Some(tool.diameter * 0.5).filter(|r| r.is_finite() && *r > 0.0)
}

/// Is the operation one that this file judges (the module law)? One that the
/// program sim refuses is.
fn judged(world: &World, op: &(String, Entity)) -> bool {
    model::toolpath_of(world, &op.1).is_some()
        && model::operation_of(world, &op.1).is_some_and(|o| cut_of(world, &o) != Cut::NotCounted)
        && plan_ops(world, std::slice::from_ref(op)).map_or(true, |p| p.iter().all(|p| p.lathe.is_none() && p.electrode.is_none()))
}

/// The first move of the operation that the standing stock refuses. The cuts
/// of the operation are in `rim` when this returns.
fn of_operation(world: &World, name: &str, e: &Entity, setup: Option<&str>, rim: &mut Rim) -> Option<String> {
    let op = model::operation_of(world, e)?;
    let probe = match cut_of(world, &op) {
        Cut::NotCounted => return None,
        Cut::Nothing => true,
        Cut::Counted => false,
    };
    let cache = model::toolpath_of(world, e)?;
    let (tool, body, _, neck) = match super::tool_gate::job_tool(world, &op) {
        Ok(t) => t,
        Err(why) => return Some(format!("its tool cannot be judged against the stock beside this setup's own stock ({why})")),
    };
    let geom = tool.geom();
    let stack = crate::tool_body::stack(&geom, body.as_ref()).with_neck(neck);
    let mut bands = stack.shank_bands(&geom);
    bands.extend(stack.bands.iter().copied());
    bands.retain(|b| b.len > 0.0 && b.r > 0.0);
    let planned = match plan_ops(world, &[(name.to_owned(), *e)]) {
        Ok(p) => p,
        Err(why) => return Some(format!("its cut cannot be judged against the stock beside this setup's own stock ({why})")),
    };
    if planned.iter().any(|p| p.lathe.is_some() || p.electrode.is_some()) {
        return None;
    }
    let moves = &cache.path.moves;
    if planned.iter().any(|p| p.rotary.is_some()) || moves.iter().any(|m| m.rotary.is_some()) {
        // The part turns, and the standing stock with it.
        let low = moves.iter().map(|m| lowest(m, &bands)).fold(f64::INFINITY, f64::min);
        return (low < rim.top() - TOL).then(|| {
            format!("a rotary path goes to {}, below the stock that the setup before leaves standing to {} beside this setup's own stock, and cannot be judged against it", z(low), z(rim.top()))
        });
    }
    if !cache.path.is_prismatic() {
        bands.push(HolderBand { above: 0.0, len: geom.flute_len.max(0.0), r: tool.diameter * 0.5 });
        return match rim.leans_into(&cache.path, &bands) {
            Ok(met) => met.and_then(|(i, top)| moves.get(i).map(|m| {
                format!("the tilted tool comes, in move {i} at {}, to stock that the setup before leaves standing to {} beside this setup's own stock, and cannot be judged against it", z(m.from.z.min(m.to.z)), z(top))
            })),
            Err(why) => Some(format!("its tilted path cannot be judged against the stock beside this setup's own stock ({why})")),
        };
    }
    let radius = tool.diameter * 0.5;
    let wide = super::thread_op::sim_radius(&tool, &op.params).is_ok_and(|core| core < radius - TOL);
    let passes = passes_of(&planned, moves.first().map_or(0.0, |m| m.from.z));
    let tool = RimTool { passes, radius, wide, bands };
    let own_top = crate::setup_stock::effective_stock_aabb(world, setup).map_or(f64::NEG_INFINITY, |b| b.max.z);
    let stated = super::resolve_params_folded(world, setup, Some(&op.src), &op.params, None).ok().and_then(|hs| hs.face_top.or(hs.top));
    let plan_top = stated.map_or(own_top, |t| t.max(own_top));
    let mut found = None;
    for (i, m) in moves.iter().enumerate() {
        let hit = match rim.take(m, &tool) {
            Ok(hit) => hit,
            Err(why) => return found.or(Some(format!("move {i} cannot be judged against the stock beside this setup's own stock ({why})"))),
        };
        if found.is_some() {
            continue; // the cut still counts for the operations after it
        }
        // Only the touch itself is there to meet material.
        let touch = probe && cache.path.probes.iter().any(|t| t.index == i);
        let how = match m.kind {
            MoveKind::Rapid => How::Rapid,
            _ if probe => How::Probe,
            _ => How::Cut(plan_top),
        };
        found = said(i, m, hit.cut.filter(|_| !touch), hit.body, how);
    }
    found
}

/// The lowest point of a tool with `bands` over its tip in one move of a rotary
/// path. A tool on its side has its holder under its tip.
fn lowest(m: &Move, bands: &[HolderBand]) -> f64 {
    let up = m.axis.and_then(crate::cl::normalize_axis).map_or(1.0, |a| a[2]);
    let side = (1.0 - up * up).max(0.0).sqrt();
    let under = |b: &HolderBand| (b.above * up).min((b.above + b.len) * up) - b.r * side;
    m.from.z.min(m.to.z) + bands.iter().map(under).fold(0.0, f64::min)
}

/// What a move may take from the standing stock.
#[derive(Clone, Copy)]
enum How {
    Rapid,
    /// A probe on its way to a touch.
    Probe,
    /// A cut, down from this top.
    Cut(f64),
}

/// The refusal of one move: `cut` and `body` are the tops of the highest
/// column that the cutter, and the shank or holder, meet.
fn said(i: usize, m: &Move, cut: Option<f64>, body: Option<f64>, how: How) -> Option<String> {
    let low = z(m.from.z.min(m.to.z));
    let stands = |top: f64| format!("stock that the setup before leaves standing to {} beside this setup's own stock", z(top));
    match (cut, body, how) {
        (Some(top), _, How::Rapid) => Some(format!("move {i} rapids at {low} into {}", stands(top))),
        (Some(top), _, How::Probe) => Some(format!("move {i} takes the probe at {low} into {}", stands(top))),
        (Some(top), _, How::Cut(plan_top)) if top > plan_top + TOL => {
            Some(format!("move {i} cuts at {low} into {}, above the top that the operation is planned from ({})", stands(top), z(plan_top)))
        }
        (_, Some(top), _) => Some(format!("the shank or holder meets, in move {i} at {low}, {}", stands(top))),
        _ => None,
    }
}

/// A height as the refusals say it.
fn z(v: f64) -> String {
    format!("Z{}", (v * 1000.0).round() / 1000.0)
}
