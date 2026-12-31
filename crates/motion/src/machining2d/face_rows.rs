//! The stepping ladder of the facing rows and its pass budget (#691),
//! split from `face` (400-line law), and the reach law of a pass spacing:
//! the widest step that leaves no band between two passes (#8127).
//!
//! Provenance: our own; a plain arithmetic ladder, and the flat of a
//! bull-nose is its diameter less two corner radii (plain cutter
//! geometry). No vendor material consulted.

use super::face::FaceParams;
use super::face_turn;
use super::gen_error::GenError;
use super::pocket::MIN_STEP;
use crate::geo2d::{Point2, Region};

/// A refusal that names the operation-page row the user corrects.
fn named(field: &'static str, msg: String) -> GenError {
    GenError::invalid_field(msg, field)
}

impl FaceParams {
    pub(super) fn validate(&self) -> Result<(), GenError> {
        let mut vals = vec![
            self.tool_diameter,
            self.edge_over[0], self.edge_over[1],
            self.stepover,
            self.direction_angle,
            self.stepover_overrun,
            self.clearance_z,
            self.cut_z,
            self.feed,
            self.plunge_feed,
        ];
        vals.extend([self.top_z, self.stepdown, self.stock_top].into_iter().flatten());
        if !vals.into_iter().all(f64::is_finite) {
            return Err(GenError::Invalid("parameters must be finite".into()));
        }
        if let Some(t) = self.top_z {
            if t < self.cut_z {
                return Err(named(
                    "Top Z (first cut level)",
                    format!(
                        "Face: Top Z (first cut level) {t} is below Cut Z {c}. Raise Top Z or lower Cut Z.",
                        c = self.cut_z
                    ),
                ));
            }
            if self.clearance_z <= t {
                // Equality is refused too: a level sitting ON the rapid
                // plane would plunge zero-depth, and the builder drops
                // zero-length moves - a silently missing plunge.
                return Err(named(
                    "Clearance Z",
                    format!(
                        "Face: Clearance Z {cz} is not above Top Z (first cut level) {t}. Raise Clearance Z above the first cut level.",
                        cz = self.clearance_z
                    ),
                ));
            }
            if !(self.stepdown.is_some_and(|s| s > 0.0)) && t > self.cut_z {
                let s = self.stepdown.unwrap_or(0.0);
                return Err(named(
                    "Stepdown",
                    format!(
                        "Face: Stepdown {s} is not a positive depth. Set Stepdown above 0; staged facing needs a positive stepdown."
                    ),
                ));
            }
        }
        if let Some(s) = self.stepdown.filter(|s| *s <= 0.0) {
            return Err(named("Stepdown", format!("Face: Stepdown {s} is not positive. Set Stepdown above 0.")));
        }
        if self.tool_diameter <= 0.0 {
            return Err(named(
                "Tool diameter",
                format!(
                    "Face: Tool diameter {} is not positive. Choose a tool with a positive diameter.",
                    self.tool_diameter
                ),
            ));
        }
        if self.edge_over.iter().any(|o| !(0.0..=self.tool_diameter * 0.5).contains(o)) {
            return Err(GenError::Invalid("edge overrun must be from 0 to half the tool diameter".into()));
        }
        if self.stepover <= 0.0 {
            return Err(named(
                "Stepover (Y spacing)",
                format!(
                    "Face: Stepover (Y spacing) {} is not positive. Set Stepover (Y spacing) above 0.",
                    self.stepover
                ),
            ));
        }
        if self.feed <= 0.0 {
            return Err(named("Feed", format!("Face: Feed {} is not positive. Set Feed above 0.", self.feed)));
        }
        if self.plunge_feed <= 0.0 {
            return Err(named(
                "Plunge feed",
                format!("Face: Plunge feed {} is not positive. Set Plunge feed above 0.", self.plunge_feed),
            ));
        }
        if let Some(msg) = face_turn::face_direction_angle_refusal(self.direction_angle) {
            return Err(named("Direction angle", format!("Face: {msg}.")));
        }
        if self.stepover_overrun < 0.0 {
            return Err(named(
                "Stepover overrun",
                format!(
                    "Face: Stepover overrun {} is negative. Set Stepover overrun to 0 or greater.",
                    self.stepover_overrun
                ),
            ));
        }
        if self.one_way && self.blend_turns {
            return Err(named(
                "Arc turns at row ends",
                "Face: Arc turns at row ends cannot be used with One-way passes - one-way rows retract between passes instead of reversing. Turn off Arc turns or One-way passes.".into(),
            ));
        }
        if self.blend_turns {
            super::fillet_tally::corner_arc_radius(self.blend_radius, self.tool_diameter).map_err(GenError::Invalid)?;
        }
        Ok(())
    }
}

/// The limit that a refusal names for a `reach`, mm: rounded down to the
/// three decimals of the text, so the number in the text is always accepted.
#[must_use]
pub fn stated_reach(reach: f64) -> f64 {
    (reach * 1e3 + 1e-6).floor() * 1e-3
}

/// Refuses a pass spacing `step` wider than the `reach` one pass clears:
/// a band of material would stand between the passes. The one law of the
/// 2D Pocket and the Face; `whose` says what sets the reach. The text gives
/// the limit as [`stated_reach`].
pub(super) fn within_reach(what: &str, step: f64, reach: f64, whose: &str) -> Result<(), GenError> {
    if step <= reach + 1e-9 {
        return Ok(());
    }
    let most = stated_reach(reach);
    Err(GenError::Invalid(format!(
        "{what} {step:.3} mm leaves bands the tool cannot reach (at most {most:.3} mm for {whose})"
    )))
}

/// Refuses by name a Face stepover wider than its tool clears (#8127).
/// Only rows side by side can leave a band: a face that takes one row reads
/// no stepover and passes. `width` is what the tool cuts flat at the face in
/// one row (`Tool::face_width`: the diameter at the tip less two corner
/// radii), which [`FaceParams`] does not carry; `face` itself asks with the
/// diameter, the bound that holds for every tool.
pub fn face_stepover_clears(region: &Region, p: &FaceParams, width: f64) -> Result<(), GenError> {
    p.validate()?;
    let turned;
    let laid = if p.direction_angle != 0.0 {
        turned = super::face_turn::turn_region(region, -p.direction_angle.to_radians())?;
        &turned
    } else {
        region
    };
    let Some((lo, hi)) = laid.bounds() else {
        return Ok(()); // the facing law refuses an empty footprint by name
    };
    rows_clear(face_rows(lo.y, hi.y, p)?.len(), p, width)
}

/// [`face_stepover_clears`] for a face of `rows` rows.
pub(super) fn rows_clear(rows: usize, p: &FaceParams, width: f64) -> Result<(), GenError> {
    if rows < 2 {
        return Ok(());
    }
    let d = p.tool_diameter;
    if width.is_nan() || width < MIN_STEP {
        return Err(GenError::Invalid(format!(
            "stepover {:.3} mm leaves ridges between the rows: the corner radius of the {d:.3} mm tool leaves it no flat to face with - use a flat end mill, or a bull-nose with a smaller corner radius",
            p.stepover
        )));
    }
    if width < d - 1e-9 {
        let whose = format!("this tool: of its {d:.3} mm diameter, only the flat at the tip clears the face");
        return within_reach("stepover", p.stepover, width, &whose);
    }
    within_reach("stepover", p.stepover, width, "this tool")
}

/// The Y of each row of a face over `lo..hi`, low to high.
pub(super) fn face_rows(lo: f64, hi: f64, p: &FaceParams) -> Result<Vec<f64>, GenError> {
    let (d, r, [o0, o1], ext) = (p.tool_diameter, p.tool_diameter * 0.5, p.edge_over, p.stepover_overrun);
    let (lo, hi) = (lo - ext, hi + ext);
    if hi - lo + o0 + o1 > d {
        return band(lo - o0, hi + o1, r, p.stepover);
    }
    // One pass. Centred, its flat (the diameter less two overruns) covers
    // the band where both edges are free. With one free edge the band can be
    // wider than the flat: the row then moves its flat to that edge (#8127).
    // It goes less far past the other edge than the centred row does.
    if hi - lo > d - 2.0 * o0.max(o1) {
        if o1 == 0.0 && o0 > 0.0 {
            return Ok(vec![lo - o0 + r]);
        }
        if o0 == 0.0 && o1 > 0.0 {
            return Ok(vec![hi + o1 - r]);
        }
    }
    band(lo, hi, r, p.stepover)
}

/// Row centers banding [a + r, b - r]: start at the low edge's coverage
/// center, stride by `step`, and always end exactly at the high edge's
/// coverage center (a stride that would overshoot is replaced by that
/// snap; a band thinner than one tool diameter gets the single center
/// row). Never empty, never unsorted.
pub(super) fn band(a: f64, b: f64, r: f64, step: f64) -> Result<Vec<f64>, GenError> {
    let (first, last) = (a + r, b - r);
    let span = last - first;
    if span <= 0.0 {
        return Ok(vec![(a + b) * 0.5]);
    }
    pass_budget("stepover", span, step)?;
    let tol = span * 1e-9;
    let mut ys = vec![first];
    let mut y = first;
    while y + step < last - tol {
        y += step;
        ys.push(y);
    }
    if last - *ys.last().unwrap_or(&first) > tol {
        ys.push(last);
    }
    Ok(ys)
}

/// Most passes (rows or levels) one stepping ladder may lay (#691). A
/// step so small it would need more is refused by name before a single
/// entry is allocated: a 1e-9 mm stepover once asked for ~10^10 rows and
/// aborted the process on the failed allocation.
pub const MAX_PASSES: f64 = 100_000.0;

/// Refuses a `step` that would ladder `span` in more than [`MAX_PASSES`]
/// passes, or that cannot advance the coordinate at all (not finite, not
/// positive, or below the span's float resolution, where `y + step == y`
/// and the ladder would never end).
pub(super) fn pass_budget(what: &str, span: f64, step: f64) -> Result<(), GenError> {
    let n = span / step;
    let stalls = span + step == span;
    if !(step.is_finite() && step > 0.0) || !n.is_finite() || n > MAX_PASSES || stalls {
        return Err(GenError::Invalid(format!(
            "{what} {step} mm over {span:.3} mm needs more than {MAX_PASSES} passes - raise the {what}"
        )));
    }
    Ok(())
}

/// Exact `[min_x, max_x]` of `region`'s outer boundaries inside the horizontal
/// strip `[y - r, y + r]` (#10405). Because the extrema of a polygon clipped to
/// a horizontal strip are attained either at vertices inside the strip or at
/// edge intersections with `y - r` / `y + r`, this is exact with zero sampling
/// error and produces `[lo.x, hi.x]` identically for axis-aligned rectangles.
pub(super) fn strip_x_span(region: &Region, y: f64, r: f64) -> Option<(f64, f64)> {
    let (y_lo, y_hi) = (y - r, y + r);
    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut push = |x: f64| {
        if x < min_x {
            min_x = x;
        }
        if x > max_x {
            max_x = x;
        }
    };
    for l in region.loops().iter().filter(|l| l.is_ccw()) {
        let pts = l.points();
        let n = pts.len();
        for i in 0..n {
            let a = pts[i];
            let b = pts[(i + 1) % n];
            if a.y >= y_lo && a.y <= y_hi {
                push(a.x);
            }
            let dy = b.y - a.y;
            if dy.abs() <= 1e-12 {
                continue;
            }
            for ys in [y_lo, y_hi] {
                if (a.y <= ys && b.y >= ys) || (b.y <= ys && a.y >= ys) {
                    push(a.x + (ys - a.y) * (b.x - a.x) / dy);
                }
            }
        }
    }
    (min_x.is_finite() && max_x.is_finite() && max_x >= min_x).then_some((min_x, max_x))
}

/// Per-row `(x_in, x_out)` entry/exit X endpoints for `ys` over `region` with
/// tool radius `r` (#10405): each row clips to `strip_x_span(region, y, r)` and
/// extends by `r` past both ends so the full tool disc clears the boundary at
/// entry and exit. When `stepover_overrun > r` pushes an outer row past
/// `[lo.y - r, hi.y + r]`, probes at `y.clamp(lo.y, hi.y)` so the overrun row
/// stays tight to the corner rather than falling back to the unclipped AABB.
pub(super) fn row_spans(region: &Region, (lo, hi): (Point2, Point2), ys: &[f64], r: f64) -> Vec<(f64, f64)> {
    ys.iter()
        .map(|&y| {
            let (rx0, rx1) = strip_x_span(region, y, r)
                .or_else(|| strip_x_span(region, y.clamp(lo.y, hi.y), r))
                .unwrap_or((lo.x, hi.x));
            (rx0 - r, rx1 + r)
        })
        .collect()
}
