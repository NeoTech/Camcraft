//! Rest machining of the 2D Pocket on the path kernel (#3753, slice 2 of
//! K6, #4023): the rest area of the entered previous tool is one more
//! input area of the kernel's ring set. The rest plan is the old planner's
//! (`rest2d::rest_plan`), with its refusals and its status line note. The
//! kernel gets three areas from it:
//! - the cut area: the rest plan's cutter-centre area grown by the tool
//!   radius and the stock to leave, inside the pocket. The region stage
//!   shrinks it by the same distance, so each tool centre is in the
//!   pocket's own centre area and no pocket wall is cut;
//! - the stock that stands: the rest area (the load stage reads it);
//! - the cleared area: the pocket less the rest area, where the entry
//!   stage may come down in a cleared column.
//!
//! Only the planner switch calls it. The old rest pocket does not change.
//!
//! Prime Directive: the previous tool is trusted, as in `rest2d`. The
//! converter makes each move down from the clearance height a plunge-feed
//! move, so a wrong previous tool gives a heavier cut, never a rapid into
//! stock.
//!
//! Provenance: our own design record `docs/decisions/4024-path-kernel-design.md`
//! (the map row of 2D Pocket), `docs/decisions/3753-kernel-rest.md` and
//! the morphological opening of `rest2d` (Serra 1982; Held 1991). No
//! vendor material consulted.

use crate::cl::Toolpath;
use crate::geo2d::Region;

use super::face::GenError;
use super::kernel_pocket::{KernelPocketPlan, emit_kernel_plan, kernel_plans_in};
use super::pass_start::{PassStart, StartSide};
use super::pocket::PocketParams;
use super::rest2d::{RestParams, RestPlan, checked_rest_plan, rest_strategy};

/// The areas that the kernel reads for a rest pocket.
#[derive(Clone, Debug)]
pub struct KernelRestAreas {
    /// The area to cut: the kernel's region stage shrinks it by the tool
    /// radius and the stock to leave to get the cutter-centre area.
    pub cut: Region,
    /// Where stock stands: the rest area.
    pub stands: Region,
    /// Where no stock stands down to each cut depth: the pocket (less the
    /// stock to leave) less the rest area.
    pub cleared: Region,
}

/// The areas of the rest plan `plan` of the pocket `region` for the tool
/// and the stock to leave of `p`.
pub fn kernel_rest_areas(region: &Region, p: &PocketParams, plan: &RestPlan) -> Result<KernelRestAreas, GenError> {
    let reach = 0.5 * p.tool_diameter + p.stock_to_leave;
    // Inside the pocket: the region stage then keeps each tool centre in
    // the pocket's own centre area.
    let cut = plan.center.offset(reach)?.intersect(region)?;
    let target = if p.stock_to_leave > 0.0 { region.offset(-p.stock_to_leave)? } else { region.clone() };
    let cleared = target.difference(&plan.rest)?;
    Ok(KernelRestAreas { cut, stands: plan.rest.clone(), cleared })
}

/// The plans of [`rest_pocket_on_kernel`], level by level, before the converter.
pub fn rest_pocket_kernel_plans(region: &Region, p: &PocketParams, rest: &RestParams) -> Result<KernelPocketPlan, GenError> {
    p.validate()?;
    // Auto reads as Waterline, as on the old route. Zigzag is refused by
    // name in the recipe (slice 3 of #3753), Adaptive by `rest_strategy`.
    let p = &PocketParams { strategy: rest_strategy(p.strategy)?, ..*p };
    let (plan, notes) = checked_rest_plan(region, p, rest)?;
    let areas = kernel_rest_areas(region, p, &plan)?;
    // The rest areas are closed areas, and their rings are the rings of
    // all their walls (`RingRef::Boundary`): the start side is not read.
    let side = StartSide { start: PassStart::Auto, stock: None, around_part: false };
    let mut k = kernel_plans_in(&areas.cut, &areas.stands, &areas.cleared, p, &[], &side)?;
    for n in notes {
        if !k.notes.contains(&n) {
            k.notes.push(n);
        }
    }
    Ok(k)
}

/// The 2D Pocket of `region` on the path kernel, cutting only what the
/// entered previous tool of `rest` left. Refused by name: each refusal of
/// the old rest pocket (a previous tool that is not larger, no rest
/// material, rest material that the tool cannot reach, the Adaptive
/// strategy, the rest stock of the previous operations), the Zigzag
/// strategy, and each refusal of a kernel stage.
pub fn rest_pocket_on_kernel(region: &Region, p: &PocketParams, rest: &RestParams) -> Result<Toolpath, GenError> {
    emit_kernel_plan(rest_pocket_kernel_plans(region, p, rest)?)
}
