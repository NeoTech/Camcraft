//! The stock footprint the 2D Offset's pass start reads (#3316), in the
//! area's own frame: a start ring whose disc stands off it runs in open
//! air, one on it runs along a wall (named on the toolpath). Read from
//! the job's stock the way the corner-relief law reads it. Provenance:
//! our own; no vendor material consulted.

use crate::cl::TiltedFrame;
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::{Triangle, slice};

use super::material::FOOTPRINT_SAMPLES;
use super::{Material, OpParams, SrcRef};

/// The judged stock's XY footprint in the operation's frame; `None` when
/// no stock is known (every start ring then reads as a wall).
pub(super) fn footprint(
    stock_region: Option<&Region>,
    frame: Option<&TiltedFrame>,
    stock_facets: Option<&[Triangle]>,
    src: &SrcRef,
    params: &OpParams,
    material: &Material,
) -> Option<Region> {
    match frame {
        None => stock_region.cloned(),
        Some(f) => super::material_source::judged_stock(stock_facets, src, params, material)
            .map(|t| f.local_facets(t))
            .and_then(|t| slice::project(&t, FOOTPRINT_SAMPLES).ok())
            .filter(|r| !r.is_empty()),
    }
}

/// #5445: the judged stock's convex hull in the operation's frame. It is
/// never smaller than the stock at any height, so a tool disc that stands
/// off it stands in the air beside the stock: a lead plunges there. The
/// slices of [`footprint`] can miss where the stock is widest between two
/// of them (a flange, a draft), which would put such a plunge over metal.
pub(super) fn hull(
    frame: Option<&TiltedFrame>,
    stock_facets: Option<&[Triangle]>,
    src: &SrcRef,
    params: &OpParams,
    material: &Material,
) -> Option<Region> {
    let t = super::material_source::judged_stock(stock_facets, src, params, material)?;
    let local;
    let t = match frame {
        None => t,
        Some(f) => {
            local = f.local_facets(t);
            &local[..]
        }
    };
    let pts: Vec<Point2> = t.iter().flat_map(|f| [f.a, f.b, f.c]).map(|q| Point2::new(q.x, q.y)).collect();
    Region::new(vec![Loop::convex_hull(&pts).ok()??]).ok()
}
