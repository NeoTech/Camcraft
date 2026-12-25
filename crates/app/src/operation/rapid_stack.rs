//! #9001: generate's wiring of `verify::rapid_stack_hits` - the shank and the holder on a lateral rapid, read against the stock that stands beside or under the cutter; our own reading of the shop rule "the whole tool must clear the work on a rapid", no vendor material consulted.

use crate::cl::Toolpath;
use crate::geometry::{Triangle, slice};
use crate::stock_sim::Columns;
use crate::verify::{self, StandingStock, VerifyContext, Warning};

use super::drill_prior::PriorCell;
use super::material::FOOTPRINT_SAMPLES;

/// Name each lateral rapid whose shank or holder meets standing stock, in
/// the frame that `cx` was judged in. `stock` is the raw stock's own solid
/// (`stock_top_law::kerf_stock`) and `known` whether its chord is known
/// (#1056): an unknown chord gives an outline, never a proof of air.
///
/// The program ahead is cut only when the raw stock does not clear a
/// rapid. It is read on the sure grid (#6224); where a carried stock has
/// none, on the grid of this setup's own cuts over the stock that entered
/// it uncut (#7236). With neither, and in a 3+2 plane's frame (`prior` is
/// `None`), the raw stock stands, as for the cutter's own rapid law.
///
/// `excess` is `material::judged_excess`, the number that `stamp_9001` reads:
/// the mark of an unknown chord is not in it. As a number the mark would put
/// each holder through the block, and a vouch does not judge the path again.
pub(super) fn judge(
    path: &Toolpath,
    cx: &VerifyContext,
    bodies: &[std::ops::Range<usize>],
    (stock, known, excess): (Option<&[Triangle]>, bool, f64),
    prior: Option<&mut PriorCell>,
    warns: &mut Vec<Warning>,
) {
    let cx = &VerifyContext { model_excess: excess, ..cx.clone() };
    let solid = stock.filter(|_| known);
    let suspects = verify::rapid_stack_suspects(path, cx, solid);
    if suspects.is_empty() {
        return;
    }
    // The setup's own grid starts at the top of the carried stock. A block that
    // the setup declares higher is not in it, so it proves no air there (#9049).
    let raw_top = stock.map_or(cx.stock_top_z, |s| s.iter().flat_map(|t| [t.a.z, t.b.z, t.c.z]).fold(f64::NEG_INFINITY, f64::max));
    let holds_the_top = |d: &&crate::stock_sim::Dexel| d.stock_z >= raw_top - cx.z_tol;
    let dex = prior.and_then(|p| if p.sure().is_some() { p.sure() } else { p.setup_sure().filter(holds_the_top) });
    let columns = dex.map(Columns::of_grid);
    // The projected outline: a Stock source has none in its context, and
    // its region is the operation's own, not the block's.
    let outline = match (&columns, stock) {
        (None, Some(s)) => slice::project(s, FOOTPRINT_SAMPLES).ok().filter(|r| !r.is_empty()),
        _ => None,
    };
    let standing = StandingStock { solid, outline: outline.as_ref(), prior: columns.as_ref() };
    verify::rapid_stack_hits(path, cx, bodies, &suspects, &standing, warns);
}
