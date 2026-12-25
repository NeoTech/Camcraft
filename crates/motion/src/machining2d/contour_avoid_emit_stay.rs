//! Stay-down transition helper for 2D Contour "Do not touch" (#3344, #8250, #8330),
//! split from `contour_avoid_emit.rs` to stay within the 400-line law.
//! Provenance: clean-room per-level keep-out stay-down checking; no vendor material consulted.

use camcraft_sim::verify::AvoidSpec;

use crate::cl::PathBuilder;
use crate::geo2d::{Point2, Region};

use super::super::arcs::{Seg, push_segs};
use super::super::contour::ContourParams;
use super::super::contour_avoid_clip::{legal_regions, segs_clear_of};
use super::super::contour_avoid_piece::AvoidSink;
use super::super::contour_entry::say;
use super::super::contour_link::{Stay, at_level_seam, push_stay};
use super::super::contour_stay_default::push_lead_out;
use super::super::face::GenError;
use super::super::fillet::Legal;

/// Try to stay down onto `(z)` at `poly[0]` when `stay_in` is planned and
/// the descent is clear of `avoid`. Returns `true` when the level was emitted.
#[allow(clippy::too_many_arguments)]
pub(super) fn try_stay_down(
    b: &mut PathBuilder,
    stay_in: Option<Stay>,
    stay_out: bool,
    rz: &[f64],
    rzi: usize,
    z: f64,
    poly: &[Point2],
    walk: &[Seg],
    lead_off: &[Seg],
    p: &ContourParams,
    avoid: &AvoidSpec,
    base_legal: &Region,
    inside: bool,
    pad: f64,
    ko_cut: &Region,
    sink: &mut AvoidSink,
) -> Result<bool, GenError> {
    let Some((s, &zp)) = stay_in.zip(rzi.checked_sub(1).and_then(|i| rz.get(i))) else {
        return Ok(false);
    };
    let ko_stay = avoid.keepout_region(z, zp, pad).map_err(GenError::Invalid)?;
    let at = b.at();
    let at_seam = !sink.first_entry && at_level_seam(b, zp, poly[0]);
    let clear = match s {
        Stay::Laps(_) => segs_clear_of(poly[0], walk, &ko_stay),
        Stay::Plunge | Stay::Arc => !ko_stay.contains(poly[0]),
    };
    if at_seam && clear {
        let (_, stay_reg) = legal_regions(base_legal, inside, &ko_stay, &ko_stay)?;
        let legal_stay = Legal { region: &stay_reg, inside, air_left: Some(p.climb) };
        // `false`: `push_stay` named its own reason (#8330).
        if push_stay(b, s, poly, walk, zp, z, p, &legal_stay, &mut sink.lead_notes) {
            sink.first_entry = false;
            push_segs(b, walk, z, p.feed);
            // #8250: a way out that the keep-out blocks here is blocked below too.
            if !stay_out || segs_clear_of(poly[poly.len() - 1], lead_off, ko_cut) {
                push_lead_out(b, poly.last().copied(), lead_off, z, p.feed, stay_out);
            }
            return Ok(true);
        }
    } else {
        let why = if !at_seam {
            format!(
                "the tool stands at ({:.3}, {:.3}), not at the level start ({:.3}, {:.3})",
                at.x, at.y, poly[0].x, poly[0].y
            )
        } else {
            format!("protected 'Do not touch' {} blocks the descent", avoid.names_list())
        };
        say(
            &mut sink.lead_notes,
            format!(
                "level link: no stay-down onto Z {z:.3} at ({:.3}, {:.3}) - {why}; retract and re-enter there",
                poly[0].x, poly[0].y
            ),
        );
    }
    Ok(false)
}
