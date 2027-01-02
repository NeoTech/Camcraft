//! The second reading of a leaning rapid that [`super::judge`] names (#9395, #10114): on the sure grid of the upright operations ahead. Our own reading of the shop rule "the whole tool must clear the work on a rapid"; no vendor material consulted.

use crate::cl::Toolpath;
use crate::stock_sim::Columns;
use crate::verify::{self, StandingStock, VerifyContext, Warning};

use super::super::drill_prior::PriorCell;
use super::RawStock;

/// Read each finding of `warns` from `before` on again, against what the upright
/// operations ahead surely left ([`PriorCell::upright_sure`]). The first reading was
/// of the raw stock, or of the cuts of this setup alone. Each of the two holds all of
/// the metal, so a rapid that one of them clears is clear.
///
/// The mesh error of a carried stock is added to the tool. Where only the box round
/// that stock is known, the findings stand.
pub(super) fn leaning(
    path: &Toolpath,
    cx: &VerifyContext,
    bodies: &[std::ops::Range<usize>],
    raw: &RawStock<'_>,
    prior: Option<&mut PriorCell>,
    before: usize,
    warns: &mut Vec<Warning>,
) {
    let named = |w: &Warning| match *w {
        Warning::ShankHit { at, .. } | Warning::RapidInStock { at } => Some(at),
        _ => None,
    };
    let found: Vec<usize> = warns.iter().skip(before).filter_map(named).collect();
    let stock = raw.carried;
    let error = match &stock.carried {
        Some(carried) => carried.error,
        None if stock.boxed => return,
        None => 0.0,
    };
    if found.is_empty() {
        return;
    }
    let Some(grid) = prior.and_then(PriorCell::upright_sure) else { return };
    warns.truncate(before);
    let cx = &VerifyContext { model_excess: cx.model_excess.max(0.0) + error, ..cx.clone() };
    let standing = StandingStock { solid: None, outline: None, facets: None, prior: Some(&Columns::of_grid(grid)) };
    verify::leaning_stack_hits(path, cx, bodies, &found, &standing, warns);
}
