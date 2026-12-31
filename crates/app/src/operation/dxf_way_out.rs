//! What a refusal of a DXF cut tells the user to do (#9675). A text names a way out only when it
//! was followed up to the post, in a plate with holes, with an island in a hole, with a part in the
//! window of another one, with two parts side by side, and in a closed frame: no plunge and no feed
//! touches a contour that the job does not cut, and each contour is cut on its right side.
//!
//! Four traps decide the words. One Side of an operation goes to each of its chains. A drawing that
//! has no open contour any more gives Auto sides again, and a closed frame round the part then turns
//! them round (#10159). A chain with a stated side is cut by itself: its entry and its leads do not
//! know the other contours, so they can go through an island (#10214). And the same holds for a hole
//! on Auto when the contours round it and in it are not picked with it.
//!
//! Provenance: our own words over our own refusals; no vendor material.

macro_rules! frame {
    () => {
        "A closed frame round the part turns the sides round: take each line of it out of the drawing"
    };
}
/// An open line can be a side of an outline, and without it a hole reads as an outside.
macro_rules! no_outline {
    () => {
        "If an open line is no part of an outline, you can take it out of the drawing."
    };
}
/// The one job of a 2D Contour, and of a Plasma Profile, that knows each contour.
macro_rules! together {
    () => {
        "Then pick each closed contour of the part in one operation, with the side on Auto and no side or Reverse for a single \
         chain: the cut keeps clear of the contours that are picked with it. A side that you choose is no safe way out: the cut \
         then does not keep clear of the other contours, for example of an island in a hole."
    };
}

pub(super) const FRAME: &str = frame!();
pub(super) const NO_OUTLINE: &str = no_outline!();
pub(super) const TOGETHER: &str = together!();

/// For an unsure side in a 2D Contour and in a Plasma Profile: the drawing is the way out.
/// `collect_chains` writes this text; a 2D Chamfer puts its own in its place.
pub(super) const CONTOUR: &str = concat!("Close the gap in the drawing. ", no_outline!(), " ", together!(), " ", frame!());

/// A 2D Chamfer has one Side for all its chains. It has no lead, and its cone rides at the edge that
/// it breaks, so two operations keep clear of the other contours.
pub(super) const CHAMFER: &str = concat!(
    "Close the gap in the drawing, or pick the outlines and the holes in two operations \
     (Outside for the outlines and the islands that stay, Inside for the holes). ",
    no_outline!(),
    " ",
    frame!()
);

/// For a side that a contour round the chain can turn round (#10159), after the text of `dxf_sides`,
/// which says what to do in the drawing. For a 2D Contour and a Plasma Profile; the second one is for
/// a 2D Chamfer.
pub(super) const CONTOUR_TURNED: &str = "Then pick each closed contour of the part in one operation, with the side on Auto \
     and no side or Reverse for a single chain.";
pub(super) const CHAMFER_TURNED: &str = "Or pick the outlines and the holes in two operations \
     (Outside for the outlines and the islands that stay, Inside for the holes).";

macro_rules! crossing {
    () => {
        "Correct the drawing there, so that no closed chain crosses or touches another one. "
    };
}

/// For closed chains that cross or touch. A stated side cuts one of them through the other one.
pub(super) const CROSSING: &str = concat!(crossing!(), together!(), " ", frame!());
pub(super) const CROSSING_CHAMFER: &str = concat!(crossing!(), frame!());
