//! The piece that the part-off cut of a transfer takes off the bar, and the jaws that grip it (#4599).
//!
//! The blade cuts between the two chucks, so these checks are those of the transfer itself. They do
//! not need a later operation that reads the piece: an unload drops it, and a receiving setup can
//! have no work.
//!
//! Provenance: our own design (docs/decisions/4599-sub-spindle.md section 26).

use flecs_ecs::prelude::{Entity, World};

use super::{BLADE_GAP, FRAME_TOL, chuck_of};
use crate::accessory::Accessory;
use crate::model;
use crate::operation::TransferOp;

/// The bar of the giving setup, and where the kerf ends in it.
pub(super) struct Piece {
    pub stock: crate::geometry::Aabb,
    /// The Z of the kerf's face on the side of the piece.
    pub flank: f64,
}

/// The part-off cut the hand-over reads: its operation, its cached moves, its kept piece and
/// its blade width.
struct Cut {
    op: String,
    moves: Vec<crate::cl::Move>,
    kept: crate::turning::PartKept,
    width: f64,
}

/// The transfer's own cut. A Part operation ahead of a transfer is not read as its cut (second
/// review of #4600): it frees the piece before the receiving spindle grips it.
fn the_cut(world: &World, from: &str, (name, entity, t): (&str, Entity, &TransferOp)) -> Result<Cut, String> {
    let (op, e, kerf) = match &t.part_off {
        Some(c) => (name.to_owned(), entity, c.kerf),
        None => {
            return Err(format!(
                "{name}: the transfer states no part-off cut, so setup '{from}' hands over no piece cut off the bar - give the transfer its own part-off cut (part_off)"
            ));
        }
    };
    let path = model::toolpath_of(world, &e)
        .ok_or_else(|| format!("{name}: the part-off cut '{op}' has no toolpath yet - generate it"))?
        .path;
    let width = model::operation_of(world, &e)
        .and_then(|o| model::find_by_name(world, &o.tool))
        .and_then(|t| model::tool_of(world, &t))
        .map(|t| t.width)
        .filter(|w| w.is_finite() && *w > 0.0)
        .ok_or_else(|| format!("{name}: the blade of the part-off cut '{op}' states no width"))?;
    Ok(Cut { op, moves: path.moves, kept: kerf.kept, width })
}

/// The piece that the cut of transfer `tr` takes off the bar of `from`; a cut that does not free it,
/// or that has no room beside the jaws, is refused by name.
pub(super) fn cut_off(world: &World, from: &str, tr: (&str, Entity, &TransferOp)) -> Result<Piece, String> {
    let (name, _, t) = tr;
    let origin = crate::setup_turn::wcs_origin(world, from);
    let cut = the_cut(world, from, tr)?;
    if cut.kept != crate::turning::PartKept::CutOff {
        return Err(format!(
            "{name}: the part-off cut '{}' keeps the piece in the main chuck - a transfer hands over the piece cut off the free end",
            cut.op
        ));
    }
    let (r, station) = crate::stock_sim::deepest_cut(&cut.moves, [origin.x, origin.y])
        .ok_or_else(|| format!("{name}: the part-off cut '{}' has no cutting move", cut.op))?;
    if r > crate::stock_sim::SEVER_TOL {
        return Err(format!(
            "{name}: the part-off cut '{}' stops at diameter {:.3} mm - it does not cut through, so the piece is still joined to the bar",
            cut.op,
            2.0 * r
        ));
    }
    // The blade's CL is its band's centre; the whole kerf stands on the chuck side.
    let flank = station + 0.5 * cut.width;
    let stock = model::stock_world_aabb_for(world, Some(from)).ok_or_else(|| format!("{name}: setup '{from}' states no stock to hand over"))?;
    if !(flank > stock.min.z && flank < stock.max.z) {
        return Err(format!(
            "{name}: the kerf flank at z {flank:.3} is outside the stock of setup '{from}' (z {:.3}..{:.3})",
            stock.min.z, stock.max.z
        ));
    }
    let len = stock.max.z - flank;
    if t.grip_length > len + FRAME_TOL {
        return Err(format!(
            "{name}: the grip length {} mm is longer than the piece the transfer hands over: {len:.3} mm, from the kerf at z {flank:.3} to the stock end at z {:.3}",
            t.grip_length, stock.max.z
        ));
    }
    let gap = len - t.grip_length;
    if gap < BLADE_GAP - FRAME_TOL {
        return Err(format!(
            "{name}: the grip length {} mm leaves {:.3} mm between the jaws of the receiving chuck and the blade that cuts the {len:.3} mm piece off - at least {BLADE_GAP} mm is needed: grip the piece less deep",
            t.grip_length,
            gap.max(0.0)
        ));
    }
    Ok(Piece { stock, flank })
}

/// Where the chuck holds the part, in its own frame from its face: the jaws of a jaw chuck
/// (from the step, or the face), or the nose of a collet chuck.
fn jaw_span(a: &Accessory) -> Option<(f64, f64)> {
    match a {
        Accessory::ThreeJawChuck(c) | Accessory::FourJawChuck(c) => {
            Some((if c.stepped() { c.step_height } else { 0.0 }, c.jaw_height))
        }
        Accessory::ColletChuck(c) => Some((-c.nose_length, 0.0)),
        _ => None,
    }
}

/// The jaws of the receiving chuck, when they are as deep as the grip of the transfer.
pub(super) fn jaws(name: &str, t: &TransferOp, to: &str, (chuck, figures): (&str, &Accessory)) -> Result<(f64, f64), String> {
    let (j0, j1) = jaw_span(figures)
        .ok_or_else(|| format!("{name}: chuck '{chuck}' of setup '{to}' states no jaws or nose to grip the part"))?;
    if j1 - t.grip_length < j0 - FRAME_TOL {
        return Err(format!(
            "{name}: the grip length {} mm is deeper than chuck '{chuck}' holds the part: z {j0:.3}..{j1:.3} from its face, {:.3} mm",
            t.grip_length,
            j1 - j0
        ));
    }
    Ok((j0, j1))
}

/// Why the cut of transfer `name` of setup `from` cannot run between the two chucks, read at each
/// post. `None` with no cut, and while the cut has no toolpath: the post holds that itself.
pub(crate) fn cut_problem(world: &World, name: &str, from: &str, t: &TransferOp) -> Option<String> {
    t.part_off.as_ref()?;
    let e = model::find_by_name(world, name)?;
    model::toolpath_of(world, &e)?;
    if crate::operation::transfer::grip_problem(name, t).is_some() {
        return None; // the numbers of the transfer say it
    }
    let held = || chuck_of(world, name, &t.to_setup).map_or(Ok(()), |(chuck, _, figures)| jaws(name, t, &t.to_setup, (&chuck, &figures)).map(|_| ()));
    cut_off(world, from, (name, e, t)).map(|_| ()).and_then(|()| held()).err()
}
