//! The stock of the stage-2 setup (#4599 part c): the kept piece and the remnant as fields
//! ([`carried_stock`]), and the stock that generation in the stage-2 setup reads
//! ([`job_stock`]).
//!
//! ## The laws here
//!
//! - **The field is the stage-1 program's own.** The operations of setup A up to and including
//!   the transfer are cut on a field of A's stock by the same plan and the same cut as the
//!   stock view (`stock_view::cut_planned`): a turning operation revolves about its spindle.
//!   The kept piece and the remnant are that one field, cut at the kerf plane and viewed
//!   through the turn (`Handover::kept`, `Handover::remnant`); nothing is sampled again.
//! - **Generation reads the envelope.** A stage-2 operation reads A's stock shell turned into B
//!   and cut at the kerf plane (`Handover::envelope`). Where stage 1 turned the piece down, the
//!   envelope holds more material than the piece, never less: an approach clears the bar, and
//!   the parted face is exact. The rest laws that read the program ahead in columns do not read
//!   it (`distrust_prior`): the raw envelope judges.
//! - **A stated stock of B must hold the piece.** The heights of B (top of stock, bottom of
//!   stock) read B's own stock. When B states one that does not hold the kept piece, a clearance
//!   read from it could stand in the material: refused by name. A B with no stock of its own
//!   leaves those heights unresolved (their own refusal).
//!
//! Provenance: our own design (docs/decisions/4599-sub-spindle.md 4.4, 9). No vendor material
//! consulted.

use flecs_ecs::prelude::World;

use crate::geometry::{Point3, Triangle};
use crate::model;
use crate::stock_sim::carry::Entry;
use crate::stock_sim::{CarriedField, Handover};

/// What a transfer leaves on each side of the kerf.
#[derive(Clone, Debug)]
pub struct Handed {
    /// The hand-over's numbers and frames.
    pub handover: Handover,
    /// The kept piece, in the stage-2 frame.
    pub kept: CarriedField,
    /// The bar that stays in the first spindle, in the stage-1 frame.
    pub remnant: CarriedField,
    /// The field's cell edge, mm.
    pub cell: f64,
}

/// The grab into setup `to` when the program enters it through a transfer: `None` when it
/// does not (no transfer, its own stock, the first setup).
///
/// # Errors
/// The carry's refusal, by name.
fn entered(world: &World, to: &str) -> Result<Option<super::Grab>, String> {
    let Some(from) = crate::setup_stock::previous(world, to) else { return Ok(None) };
    match crate::stock_sim::carry::entry(world, Some(&from), Some(to))? {
        Entry::Transfer(_) => super::grab(world, &from, to).transpose(),
        _ => Ok(None),
    }
}

/// The stock setup `to` starts from when a transfer hands it the part: the kept piece (frame
/// `to`) and the remnant (frame of the setup before it).
///
/// # Errors
/// A setup that no transfer hands a part to, every refusal of the carry, and an operation of
/// stage 1 the field cannot cut (no toolpath, a footprint that is no footprint), by name.
pub fn carried_stock(world: &World, to: &str) -> Result<Handed, String> {
    let grab = entered(world, to)?.ok_or_else(|| format!("setup '{to}' receives no part through a transfer from the setup before it"))?;
    let ops: Vec<_> = super::program(world)
        .into_iter()
        .filter(|(_, _, o)| super::in_setup(world, o, &grab.from))
        .map(|(n, e, _)| (n, e))
        .collect();
    let end = ops.iter().position(|(n, _)| *n == grab.transfer).map_or(ops.len(), |i| i + 1);
    let planned = crate::stock_sim::plan_ops(world, &ops[..end])?;
    let texels = crate::stock_view::DEFAULT_TEXELS;
    let (facets, planned, cell) = crate::stock_view::display_inputs_of(world, texels, planned, Some(grab.from.clone()))?;
    let mut stock = crate::stock_view::build_stock(&facets, cell)?;
    let pose_tol = crate::stock_sim::rotary_pose_tol(cell);
    for p in &planned {
        crate::stock_view::cut_planned(&mut stock, p, pose_tol)?;
    }
    let field = stock.field().cloned().ok_or("the stage-1 stock is not a field")?;
    let clip = |e: crate::stock_sim::ClipRefusal| format!("{}: the kerf cannot cut the stage-1 stock ({e:?})", grab.transfer);
    let kept = grab.handover.kept(field.clone()).map_err(clip)?;
    let remnant = grab.handover.remnant(field).map_err(clip)?;
    Ok(Handed { handover: grab.handover, kept, remnant, cell })
}

/// Does box `outer` hold box `inner`?
fn holds(outer: (Point3, Point3), inner: (Point3, Point3)) -> bool {
    const TOL: f64 = 1e-6;
    let ((o0, o1), (i0, i1)) = (outer, inner);
    [i0.x - o0.x, i0.y - o0.y, i0.z - o0.z, o1.x - i1.x, o1.y - i1.y, o1.z - i1.z].iter().all(|d| *d >= -TOL)
}

/// A stock shell and its box.
type Shell = (Vec<Triangle>, (Point3, Point3));

/// The stock an operation of `setup` reads when a transfer hands that setup the part: the
/// envelope of the kept piece and its box (frame of `setup`), with the setup it comes from (the
/// contour dive cover reads that stock's mesh error, #5438). `None` when the setup is not
/// entered through a transfer.
///
/// # Errors
/// The carry's refusal, a stage-1 stock with no shell, and a stated stock of `setup` that does
/// not hold the kept piece, by name.
pub(crate) fn job_stock(world: &World, setup: Option<&str>) -> Result<Option<(Shell, String)>, String> {
    let Some(to) = crate::setup::effective(world, setup) else { return Ok(None) };
    let Some(grab) = entered(world, &to)? else { return Ok(None) };
    let from = &grab.from;
    let shell = model::find_by_name(world, &crate::setup::stock_entity_name(world, Some(from)))
        .and_then(|e| model::world_facets(world, &e))
        .ok_or_else(|| format!("{}: setup '{from}' states no stock to hand over", grab.transfer))?;
    let kept = grab.handover.kept_box();
    if let Some(own) = model::stock_world_aabb_for(world, Some(&to))
        && !holds((own.min, own.max), kept)
    {
        let (lo, hi) = kept;
        return Err(format!(
            "{}: setup '{to}' states a stock that does not hold the piece the transfer hands over (x {:.3}..{:.3}, y {:.3}..{:.3}, z {:.3}..{:.3}) - its heights would read the wrong stock; enlarge that stock or remove it",
            grab.transfer, lo.x, hi.x, lo.y, hi.y, lo.z, hi.z
        ));
    }
    Ok(Some(((grab.handover.envelope(&shell), kept), from.clone())))
}
