//! Issue #1091: generate's wiring of `verify::acquit_by_stock_top` - a vertical dive the column law convicted against the stock's highest point is re-read against the stock and part solids under the tool; our own reading of the shop rule "never rapid into uncut stock", no vendor material consulted.

use std::borrow::Cow;

use crate::cl::Toolpath;
use crate::geometry::Triangle;
use crate::tools::ToolGeom;
use crate::verify::{self, Mode, Warning};

use super::material::Z_TOL;

/// Re-read `warns`' dive convictions against the solids that bound what
/// the op can meet, in the path's own frame: `stock`, the stock the
/// column law judged (`material_source::judged_stock`), and `part`, the
/// op's own material. With no judged stock the column law read the op's
/// region in its place - no solid bounds that reading, so every
/// conviction stands. The caller passes no stock either when the stock's
/// chord is unknown (#1091 review, #1056: a from-model copy whose source
/// is gone - `model_fidelity::stock_fidelity_known`). `excess` is the op's model excess (#864/#904):
/// the material may stand that much outside its facets. Only removes
/// convictions (see the sim's module).
pub(super) fn acquit(
    path: &Toolpath,
    mode: Mode,
    stock: Option<&[Triangle]>,
    part: &[Triangle],
    tool: &ToolGeom,
    excess: f64,
    warns: &mut Vec<Warning>,
) {
    let Some(stock) = stock else { return };
    if !warns.iter().any(|w| matches!(w, Warning::RapidInStock { .. })) {
        return;
    }
    verify::acquit_by_stock_top(path, mode, &[stock, part], tool, Z_TOL, excess, warns);
}

/// #4816: the stock solid a tilted plane's shank law may read under its
/// corner cap (`VerifyContext::stock_solid`), in the plane's frame.
/// `judged` is the judged stock's facets in that frame, and `stock_box`
/// builds the stock box there for a stock that has no facets (a box or a
/// cylinder: the box is the solid, or holds it). An unknown stock chord
/// (#1056, `model_fidelity::stock_fidelity_known`) gives no solid, and
/// never the box in its place: the corner cap stands and the hit stays.
/// The sim gates what is passed here once more (closed shell, excess).
pub(super) fn tilted_solid<'a>(
    judged: Option<&'a [Triangle]>,
    fidelity_known: bool,
    stock_box: impl FnOnce() -> Option<Vec<Triangle>>,
) -> Option<Cow<'a, [Triangle]>> {
    if !fidelity_known {
        return None;
    }
    match judged {
        Some(s) if !s.is_empty() => Some(Cow::Borrowed(s)),
        _ => stock_box().filter(|s| !s.is_empty()).map(Cow::Owned),
    }
}

#[cfg(test)]
mod tests {
    use super::tilted_solid;
    use crate::geometry::{Point3, cube};

    /// #5645 review: a stock whose chord is unknown is no solid to acquit
    /// against, and the box does not stand in for it.
    #[test]
    fn an_unknown_stock_chord_passes_no_solid_and_no_box() {
        let mesh = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(10.0, 10.0, 10.0));
        let facets = mesh.facets.to_vec();
        let boxed = || Some(facets.clone());
        assert!(tilted_solid(Some(&facets), false, boxed).is_none());
        assert!(tilted_solid(Some(&[]), false, boxed).is_none());
        assert!(tilted_solid(None, false, boxed).is_none());
        // Known: the judged stock, or the box for a stock with no facets.
        assert_eq!(tilted_solid(Some(&facets[..2]), true, boxed).map(|s| s.len()), Some(2));
        assert_eq!(tilted_solid(None, true, boxed).map(|s| s.len()), Some(facets.len()));
        assert!(tilted_solid(None, true, || Some(Vec::new())).is_none());
        assert!(tilted_solid(None, true, || None).is_none());
    }
}
