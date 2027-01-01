//! What a refusal of a DXF cut tells the user to do (#9675). A text names a way out only when it
//! was followed up to the post, in a plate with holes, with an island in a hole, with a part in the
//! window of another one, with two parts side by side, and in a closed frame: no plunge and no feed
//! touches a contour that the job does not cut, and each contour is cut on its right side.
//!
//! Four traps decide the words. One Side of an operation goes to each of its chains. A drawing that
//! has no open contour any more gives Auto sides again, and a closed frame round the part then turns
//! them round (#10159). A 2D Contour keeps clear of the closed contours of the drawing (#10214), but
//! not of an open one (#10249), and an open one is what these texts are about. A Plasma Profile keeps
//! clear of the contours that are picked with its own only, so its leads can go through an island.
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
/// The job of a 2D Contour that is right in each drawing whose contours are closed.
macro_rules! on_auto {
    () => {
        "Then pick each closed contour of the part in one operation, with the side on Auto."
    };
}
macro_rules! together {
    () => {
        concat!(
            on_auto!(),
            " A side that you choose is no safe way out while a contour is open: the cut keeps clear of the closed contours of \
             the drawing, but it can go through an open one."
        )
    };
}
/// The one job of a Plasma Profile that knows each contour.
macro_rules! together_plasma {
    () => {
        "Then pick each closed contour of the part in one operation, with the side on Auto and no side or Reverse for a single \
         chain: the cut keeps clear of the contours that are picked with it. A side that you choose is no safe way out: the cut \
         then does not keep clear of the other contours, for example of an island in a hole."
    };
}

pub(super) const FRAME: &str = frame!();
pub(super) const NO_OUTLINE: &str = no_outline!();
pub(super) const TOGETHER: &str = together!();
pub(super) const TOGETHER_PLASMA: &str = together_plasma!();

/// For an unsure side in a 2D Contour: the drawing is the way out. `collect_chains` writes this
/// text; a 2D Chamfer and a Plasma Profile put their own in its place.
pub(super) const CONTOUR: &str = concat!("Close the gap in the drawing. ", no_outline!(), " ", together!(), " ", frame!());
pub(super) const PLASMA: &str = concat!("Close the gap in the drawing. ", no_outline!(), " ", together_plasma!(), " ", frame!());

/// A 2D Chamfer has one Side for all its chains. It has no lead, and its cone rides at the edge that
/// it breaks, so two operations keep clear of the other contours.
pub(super) const CHAMFER: &str = concat!(
    "Close the gap in the drawing, or pick the outlines and the holes in two operations \
     (Outside for the outlines and the islands that stay, Inside for the holes). ",
    no_outline!(),
    " ",
    frame!()
);

macro_rules! holes_or_parts {
    () => {
        "CamCraft cannot know if these contours are holes or parts. "
    };
}
/// For picks that a contour which is not cut stands round (#10159): the lines do not say if it is a
/// plate or a frame, so the person says it. For a 2D Contour, which keeps clear of each closed contour
/// of the drawing (#10214), and for a 2D Chamfer, which has no lead. It does not say to pick the
/// contour too: then it is cut.
pub(super) const STATE_SIDE: &str = concat!(
    holes_or_parts!(),
    "If they are holes, set Side to Inside. If they are parts, set Side to Outside. If there are both, use two operations, one for each Side."
);
/// A Plasma Profile has a side for each chain only, and it keeps clear of the picked contours only.
pub(super) const STATE_SIDE_PLASMA: &str = concat!(
    holes_or_parts!(),
    "In Per-chain overrides, if they are holes, set each Side to Inside. If they are parts, set each Side to Outside. \
     The torch keeps clear only of the contours that are picked with them: if an island stands in a hole, pick it too, with Outside. \
     Look at each lead beside a contour that is not picked."
);
/// A Laser Profile has no side to state: it reads the side from the rings that it cuts.
pub(super) const STATE_SIDE_LASER: &str = concat!(
    holes_or_parts!(),
    "A Laser Profile has no Side: it reads the side from the contours that it cuts. If they are holes, pick each contour of the part \
     round them too: the outline is then cut last. Holes alone cannot be cut here. If they are parts, take each contour round them \
     out of the drawing. Do not pick a frame: it turns the sides round."
);

/// For the other sides that a contour round the chain can turn round (#10159), after the text of
/// `dxf_sides`, which says what to do in the drawing. For a 2D Contour and a Plasma Profile; the
/// second one is for a 2D Chamfer.
pub(super) const CONTOUR_TURNED: &str = "Then pick each closed contour of the part in one operation, with the side on Auto \
     and no side or Reverse for a single chain.";
pub(super) const CHAMFER_TURNED: &str = "Or pick the outlines and the holes in two operations \
     (Outside for the outlines and the islands that stay, Inside for the holes).";

macro_rules! crossing {
    () => {
        "Correct the drawing there, so that no closed chain crosses or touches another one. "
    };
}

/// For closed chains that cross or touch. As for [`CONTOUR`], the two others have their own text.
pub(super) const CROSSING: &str = concat!(crossing!(), on_auto!(), " ", frame!());
pub(super) const CROSSING_PLASMA: &str = concat!(crossing!(), together_plasma!(), " ", frame!());
pub(super) const CROSSING_CHAMFER: &str = concat!(crossing!(), frame!());

/// An outline that is only a HATCH is no contour, so no cut knows it (#10168).
macro_rules! hatch {
    () => {
        "Draw each outline of the part as lines and delete the HATCH"
    };
}

/// For a chain whose outline can be a HATCH only. It has the trap of an open contour: with a stated
/// side, a lead can go through the outline that is not drawn. The three others have their own text.
pub(super) const HATCH: &str = concat!(
    hatch!(),
    ". ",
    on_auto!(),
    " A side that you choose is no safe way out while an outline is only a HATCH: the cut keeps clear of the closed contours of \
     the drawing, but it can go through that outline. ",
    frame!()
);
pub(super) const HATCH_PLASMA: &str = concat!(hatch!(), ". ", together_plasma!(), " ", frame!());
pub(super) const HATCH_CHAMFER: &str = concat!(
    hatch!(),
    ", or pick the outlines and the holes in two operations \
     (Outside for the outlines and the islands that stay, Inside for the holes). ",
    frame!()
);
pub(super) const HATCH_LASER: &str = concat!(hatch!(), ". A laser profile has no side for one chain. ", frame!());
