//! The winding law of a V-Carve source (#9200). The rules of #9097 and #9170
//! find an engraving by the faces that look up. A floor whose facets are
//! wound inwards looks down, so it is not found, and the carve cuts the
//! finished land. So a body that the carve reaches must tell its outside:
//! closed, and wound outwards. Each other body is refused by name.
//!
//! The law comes after the other rules: where they see the engraving, their
//! words say more.
//!
//! Provenance: our own glue over `pick::winding` (its head names its
//! sources). No vendor material consulted.

use crate::geometry::Triangle;
use crate::pick::winding::{BodyWinding, verdict_for, winding_of};

use super::super::GenError;

/// Refuses `facets` when a body with a facet that `reached` accepts does not
/// tell its outside.
///
/// # Errors
/// [`GenError::Invalid`] with what is wrong with the body, and the ways out.
pub(super) fn tells_outside(facets: &[Triangle], reached: impl Fn(&Triangle) -> bool) -> Result<(), GenError> {
    let which: Vec<u32> = (0u32..).zip(facets).filter(|(_, t)| reached(t)).map(|(i, _)| i).collect();
    if which.is_empty() {
        return Ok(());
    }
    let Some(why) = fault(verdict_for(&winding_of(facets), &which)) else { return Ok(()) };
    Err(GenError::Invalid(format!(
        "V-Carve finds an engraving in a model by the side of each facet that is outside, and the model has a body {why}, so an engraving in it can be missed and its finished top face cut - repair the mesh or export the model again, pick the edges of the engraving, or (also on a tilted plane) use a model of only the letters as the source"
    )))
}

/// What is wrong with a body of this winding; None when it tells its outside.
fn fault(v: Option<BodyWinding>) -> Option<&'static str> {
    Some(match v {
        Some(BodyWinding::Outward) => return None,
        Some(BodyWinding::Mixed) => "with facets that are wound both ways",
        Some(BodyWinding::InsideOut) => "that is wound inside-out",
        Some(BodyWinding::Open) => "with an open shell",
        Some(BodyWinding::NonManifold) => "with an edge that more than two facets share",
        Some(BodyWinding::Flat) => "with no volume",
        None => "with no readable facet",
    })
}
