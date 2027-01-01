//! Rotary Offset's area at the two ends of the model (#10435). The ladder
//! keeps the centre of the ball one tool radius and the leave inside the
//! area. An area that stops at the end plane of the model thus leaves a
//! ring of stock there: the ball is one radius wide only one radius over
//! its tip. [`rect_ends`] moves that side out by the same distance, so the
//! centre goes to the end plane and not past it, as Rotary Parallel's does
//! at a held end ([`super::rotary_ends`]).
//!
//! No level under the skin of an end gets past it: there the centre stands
//! the same distance off the end face, and the area has only that distance
//! past the face. A side that the height window puts inside the model stays
//! where it is: the window limits the edge of the tool (#4687).
//!
//! Provenance: the offset of a rectangle, elementary geometry; facing and
//! turning practice from machine-tool handbooks. No vendor material.

/// How far (mm) a window side can be inside the end plane and still name
/// it: the rounding of a world height read as a station.
const AT_END: f64 = 1e-6;

/// The two sides of the area along the axis: `window` (the stations to
/// rough, inside `work`), with `pad` more at each side that is an end of
/// the model. `pad` is the distance the ladder keeps the centre inside.
pub(super) fn rect_ends(work: (f64, f64), window: (f64, f64), pad: f64) -> (f64, f64) {
    let lo = if window.0 <= work.0 + AT_END { window.0 - pad } else { window.0 };
    let hi = if window.1 >= work.1 - AT_END { window.1 + pad } else { window.1 };
    (lo, hi)
}

#[cfg(test)]
mod tests {
    use super::rect_ends;

    #[test]
    fn only_a_side_at_an_end_of_the_model_moves_out() {
        let work = (-60.0, 0.0);
        assert_eq!(rect_ends(work, work, 3.3), (-63.3, 3.3));
        assert_eq!(rect_ends(work, (-40.0, 0.0), 3.3), (-40.0, 3.3));
        assert_eq!(rect_ends(work, (-60.0, -5.0), 3.3), (-63.3, -5.0));
        assert_eq!(rect_ends(work, (-59.0, -1.0), 3.3), (-59.0, -1.0));
    }

    #[test]
    fn a_side_off_the_end_by_rounding_is_at_the_end() {
        let (lo, hi) = rect_ends((-60.0, 0.0), (-60.0 + 1e-9, -1e-9), 3.3);
        assert!((lo + 63.3).abs() < 1e-6 && (hi - 3.3).abs() < 1e-6, "{lo} {hi}");
    }
}
