//! The carry of the kept piece (#4599 part c): when setup B receives the part from setup A
//! through a Transfer operation, B starts from the piece that the part-off keeps. The bar
//! remnant stays in A's spindle. This module reads the hand-over from the world and refuses by
//! name each case the carry cannot hold; the numbers and the cut are
//! `camcraft_sim::stock_sim::Handover`. The stock of B (the field, and the stock that
//! generation reads) is in `transfer_carry::stock`.
//!
//! ## The frame (docs/decisions/4599-sub-spindle.md section 9)
//!
//! - Frame A is setup A's frame. Its spindle line is the world Z line through A's work offset
//!   (the lathe posts' frame). The kept piece is the piece the blade cuts off the free end: it
//!   stands above the kerf flank, up to the far end of A's stock.
//! - Frame B is setup B's frame. The chuck bound to B stands face up on B's spindle line; its
//!   face is z = 0 of the chuck (`sim::chuck`).
//! - The chuck grips the piece the grip length deep, from the top of its jaws (a jaw chuck) or
//!   its nose (a collet chuck, at the face). So the gripped end (A's far end) stands at
//!   `face + jaw top - grip_length` in frame B. The pick-off Z is the sub-spindle's machine Z
//!   (judged against its travel in `operation::transfer`); it does not place the piece.
//! - The turn from A to B is the one that B's part alignment states (`transform_between`, the
//!   same turn every other carry reads). It must turn the part over, put A's spindle line on
//!   the chuck's axis, and put the gripped end where the transfer grips it. Else the stage-2
//!   operations would cut a part placed where the piece is not: refused by name.
//!
//! ## The laws here
//!
//! - **Only for a transfer, and only when it works.** The carry replaces the #321 refusal
//!   (a hand-off on a machine that is not a mill) only for a setup that a transfer of the setup
//!   before it names, and only when every check below passes.
//! - **Refused by name:** a grip that is not a length (b2's rule); no part-off ahead of the
//!   transfer; a part-off that keeps the piece in the main chuck; a cut that stops off the axis;
//!   a grip longer than the kept piece, or so deep that the blade cuts beside the jaws; a giving
//!   setup that took the piece from the setup before it, or whose own block stands in the chuck
//!   with the stock of a setup before it (`transfer_carry::behind`); a stage 1 that may leave the piece not round, without a
//!   stated C phase; no chuck bound to B that turns with the part; a grip outside the jaws; a
//!   part alignment of B that does not agree with the grip.
//! - **A stage-1 cut is round when it turns.** An operation of A ahead of the transfer is round
//!   when its cached path posts on the work spindle (`lathe_voice`: the Turn family, an
//!   on-centre drill), or, with no path yet, when it is of the Turn family. Every other one (live
//!   milling, a drill off the axis) may leave flats, so the C phase must be stated.
//!
//! Provenance: our own design (docs/decisions/4599-sub-spindle.md 4.3, 4.4, 9), from general
//! sub-spindle practice (the second spindle grips the free end, the part is turned end for end).
//! No vendor material consulted.

use flecs_ecs::prelude::{Entity, World};

use crate::accessory::Accessory;
use crate::geometry::{Point3, transform_point};
use crate::model;
use crate::operation::{OpParams, TransferOp};
use crate::schema::{Location, Operation};
use crate::stock_sim::{Handover, LatticeTurn};

#[path = "transfer_carry_behind.rs"]
mod behind;
#[path = "transfer_carry_stock.rs"]
mod stock;
pub(crate) use behind::{program_problems, returned_to};
#[path = "transfer_carry_piece.rs"]
mod piece;
use piece::Piece;
pub(crate) use piece::cut_problem;
pub use stock::{Handed, carried_stock};
pub(crate) use stock::{box_into, job_stock, shell_into};

/// How far (mm) the gripped end and the spindle lines may miss what the transfer states.
const FRAME_TOL: f64 = 1e-6;
/// The least gap (mm) between the blade's flank and the jaws that grip the piece while it cuts.
const BLADE_GAP: f64 = 1.0;

/// The hand-over of one transfer: who, and the numbers.
#[derive(Clone, Debug)]
pub struct Grab {
    /// The transfer operation's name.
    pub transfer: String,
    /// Setup A, where the transfer runs.
    pub from: String,
    /// Setup B, the stage-2 setup.
    pub to: String,
    pub handover: Handover,
    /// The chuck of B that grips the piece, where it stands, and how deep it grips.
    pub chuck: (String, Accessory, Location),
    pub grip: f64,
}

impl Grab {
    /// What the stage-2 stock depends on, for the stamps of B's operations.
    #[must_use]
    pub fn digest(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::hash::DefaultHasher::new();
        h.write(b"camcraft-transfer-carry-v1");
        (&self.transfer, &self.from, &self.to).hash(&mut h);
        // Debug prints each float so that it reads back exactly.
        h.write(format!("{:?}", self.handover).as_bytes());
        h.finish()
    }
}

/// One operation of the program: its name, its entity, its data.
type ProgramOp = (String, Entity, Operation);

/// The operations in program order that are not suppressed, with their operation data.
fn program(world: &World) -> Vec<ProgramOp> {
    crate::setup::operation_order(world)
        .into_iter()
        .filter_map(|(n, e)| model::operation_of(world, &e).filter(|o| !o.suppressed).map(|o| (n, e, o)))
        .collect()
}

/// Does the operation belong to setup `setup`?
fn in_setup(world: &World, op: &Operation, setup: &str) -> bool {
    crate::setup::effective(world, op.setup.as_deref()).as_deref() == Some(setup)
}

/// The transfer that cuts a piece off into the chuck of setup `to`, and its setup, when `to` has no
/// operation: only that chuck holds the piece then, and no later check reads it.
pub(crate) fn cut_piece_into(world: &World, to: &str) -> Option<(String, String)> {
    let ops = program(world);
    if ops.iter().any(|(_, _, o)| in_setup(world, o, to)) {
        return None;
    }
    ops.into_iter().find_map(|(name, _, o)| match &o.params {
        OpParams::Transfer(t) if t.part_off.is_some() && t.to_setup == to => Some((name, crate::setup::effective(world, o.setup.as_deref())?)),
        _ => None,
    })
}

/// The last transfer of setup `from` that hands the part to `to`, and the operations of `from`
/// ahead of it.
fn transfer_into(world: &World, from: &str, to: &str) -> Option<(String, Entity, TransferOp, Vec<ProgramOp>)> {
    let ops: Vec<_> = program(world).into_iter().filter(|(_, _, o)| in_setup(world, o, from)).collect();
    let at = ops.iter().rposition(|(_, _, o)| matches!(&o.params, OpParams::Transfer(t) if t.to_setup == to))?;
    let mut ahead = ops;
    let (name, e, op) = ahead.get(at).cloned()?;
    ahead.truncate(at);
    let OpParams::Transfer(t) = op.params else { return None };
    Some((name, e, t, ahead))
}

/// The hand-over into setup `to` from the setup `from` before it: `None` when no transfer of
/// `from` names `to`, or when both stand on a mill (the column carry stands there); else the
/// grab, or the first reason it cannot be carried, by name.
pub(crate) fn grab(world: &World, from: &str, to: &str) -> Option<Result<Grab, String>> {
    let (name, entity, t, ahead) = transfer_into(world, from, to)?;
    let machine = match crate::stock_sim::carry::one_machine(world, from, to) {
        Ok(m) => m,
        Err(e) => return Some(Err(e)),
    };
    if crate::machine::kind(machine.1.as_ref()) == crate::machine::Kind::Mill {
        return None;
    }
    Some(build(world, from, to, (&name, entity, &t), &ahead))
}

/// Is the stage-1 operation `op` (entity `e`) sure to leave the piece round (the module law)?
fn round(world: &World, op: &Operation, e: &Entity, origin: Point3) -> bool {
    use crate::lathe_voice::{LatheVoice, voice};
    if matches!(op.params, OpParams::Probe { .. }) {
        return true; // a probe removes nothing
    }
    match model::toolpath_of(world, e) {
        Some(t) => voice(&op.params, &t.path, [origin.x, origin.y, origin.z]) == LatheVoice::WorkSpindle,
        None => op.params.kind().info().family() == crate::operation::Family::Turn,
    }
}

/// The chuck bound to setup `to` that turns with the part: its name, its placement, its
/// figures.
fn chuck_of(world: &World, name: &str, to: &str) -> Result<(String, Location, Accessory), String> {
    crate::fixture::tagged(world, Some(to))
        .into_iter()
        .find_map(|(n, e)| {
            let d = crate::fixture::def_of(world, &e)?;
            let a = d.accessory.filter(crate::accessory::chuck::is_chuck)?;
            (!d.fixed).then(|| (n, model::transform_of(world, &e).unwrap_or_default(), a))
        })
        .ok_or_else(|| {
            format!(
                "{name}: setup '{to}' has no chuck to take the part - bind a three-jaw, four-jaw or collet chuck to it that turns with the part (not fixed)"
            )
        })
}

/// Why setup `from` cannot hand a part over that it took from the setup before it, or `None`: the
/// place and the length of the piece are read from a stock that `from` states itself.
pub(crate) fn second_hand(world: &World, name: &str, from: &str) -> Option<String> {
    use crate::setup_stock;
    if setup_stock::effective(world, from) != Some(setup_stock::StockSource::FromPrevious) {
        return behind::still_held(world, name, from);
    }
    let first = setup_stock::previous(world, from).unwrap_or_default();
    Some(format!(
        "{name}: setup '{from}' works on what setup '{first}' leaves, and a transfer cannot hand that piece on: only a part cut from the giving setup's own stock can be handed over - finish the piece in '{from}'"
    ))
}

/// Every check, in order; the grab when all pass.
fn build(world: &World, from: &str, to: &str, tr: (&str, Entity, &TransferOp), ahead: &[ProgramOp]) -> Result<Grab, String> {
    let (name, _, t) = tr;
    if let Some(why) = second_hand(world, name, from) {
        return Err(why);
    }
    if let Some(why) = crate::operation::transfer::grip_problem(name, t) {
        return Err(why);
    }
    let origin = crate::setup_turn::wcs_origin(world, from);
    let Piece { stock, flank } = piece::cut_off(world, from, tr)?;
    if t.phase_deg.is_none()
        && let Some((op, _, _)) = ahead.iter().find(|(_, e, o)| !round(world, o, e, origin))
    {
        return Err(format!(
            "{name}: stage 1 (setup '{from}') cuts the part with '{op}', so the piece may not be round - the transfer must state its C phase (phase sync) to hand it over"
        ));
    }
    let (chuck, at, figures) = chuck_of(world, name, to)?;
    let up = transform_point(Point3::new(0.0, 0.0, 1.0), Point3::ZERO, at.rot);
    if (up.z - 1.0).abs() > FRAME_TOL {
        return Err(format!("{name}: chuck '{chuck}' of setup '{to}' does not stand face up on the spindle line"));
    }
    let (_, j1) = piece::jaws(name, t, to, (&chuck, &figures))?;
    let turn = frame_turn(world, name, from, to)?;
    let line = turn.apply(Point3::new(origin.x, origin.y, 0.0));
    if (line.x - at.pos.x).abs() > FRAME_TOL || (line.y - at.pos.y).abs() > FRAME_TOL {
        return Err(format!(
            "{name}: setup '{to}' holds the part off the axis of chuck '{chuck}': the main spindle line comes to x {:.3} y {:.3}, the chuck stands at x {:.3} y {:.3}",
            line.x, line.y, at.pos.x, at.pos.y
        ));
    }
    let want = at.pos.z + j1 - t.grip_length;
    let got = turn.apply(Point3::new(origin.x, origin.y, stock.max.z)).z;
    if (got - want).abs() > FRAME_TOL {
        return Err(format!(
            "{name}: setup '{to}' holds the part with its gripped end at z {got:.3}, but the transfer grips it at z {want:.3} (grip length {} below the jaw top at z {:.3} of chuck '{chuck}') - set the part alignment of '{to}' to match",
            t.grip_length,
            at.pos.z + j1
        ));
    }
    let handover = Handover { turn, stock: (stock.min, stock.max), flank };
    Ok(Grab {
        transfer: name.to_owned(),
        from: from.to_owned(),
        to: to.to_owned(),
        handover,
        chuck: (chuck, figures, at),
        grip: t.grip_length,
    })
}

/// The turn B's part alignment states from A to B, as a lattice turn that turns the part over.
fn frame_turn(world: &World, name: &str, from: &str, to: &str) -> Result<LatticeTurn, String> {
    let t = crate::setup_relative::transform_between(world, from, to).map_err(|e| format!("{name}: {e}"))?;
    let turn = LatticeTurn::from_matrix(crate::stock_sim::carry::matrix_of(t.rot), [t.pos.x, t.pos.y, t.pos.z])
        .map_err(|e| format!("{name}: setup '{to}' holds the part so that {e}"))?;
    if !turn.flips() {
        return Err(format!(
            "{name}: setup '{to}' does not hold the part end for end - the second spindle grips the free end, so its part alignment must turn the part over (180 deg about X or Y)"
        ));
    }
    Ok(turn)
}
