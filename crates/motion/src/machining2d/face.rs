//! Serpentine facing (split from `machining2d.rs` by M5.0.1); M11.1 A
//! adds the optional G2/G3 row-end reversal blends - provenance in
//! `blend.rs` (RS-274 / ISO 6983 circular interpolation, path filleting).

use crate::cl::{MoveKind, PathBuilder, Toolpath};
use crate::geo2d::{Point2, Region};
use crate::geometry::Point3;
use crate::path_picks::PathPicks;

use super::blend::{Turn, plan_reversals};
use super::face_holes::{self, FaceHoles};
use super::face_stage::{drop_to, feed_stop, levels, link};
use super::{face_keep, face_raster, face_turn};
pub use super::face_keep::FaceKeep;
// The enum moved to its own module (#261 part 2); every
// `super::face::GenError` path keeps working through this re-export.
pub use super::gen_error::GenError;
// The row ladder lives in `face_rows`; its callers keep their paths.
pub use super::face_rows::MAX_PASSES;
pub(super) use super::face_rows::{band, pass_budget};

/// Facing: clear the top plane of a footprint in straight XY passes.
///
/// The path lives in world coordinates (regions arrive in the frame the
/// stock is drawn in). Rows band the footprint's Y extent at `stepover`,
/// centered a tool radius in from each edge (less `edge_over`, #7115) so
/// the full width is covered; X runs overrun the bbox by a radius for
/// clean entry and exit. Passes snake back and forth at each cut depth,
/// with a lift through clearance between levels and across obstacles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FaceParams {
    pub tool_diameter: f64,
    /// How far the outer rows run their edge past the low and the high Y
    /// edge (#7115): half of what the diameter is wider than the flat at the
    /// tip (a bull's corner radius; more under a lead angle, #8127), so the
    /// flat meets the edge; 0 where a wall stands there, and for a square or
    /// ball cutter.
    pub edge_over: [f64; 2],
    /// Pass spacing in Y; the overlap 2r - stepover is what leaves the
    /// scallop height, which facing simply accepts.
    pub stepover: f64,
    /// Rapid plane above the material.
    pub clearance_z: f64,
    /// The finished surface height.
    pub cut_z: f64,
    /// Top Z for depth staging. With no Top Z, a stepdown uses the stock top.
    pub top_z: Option<f64>,
    /// Maximum depth per pass when present; must be positive.
    pub stepdown: Option<f64>,
    pub feed: f64,
    pub plunge_feed: f64,
    /// Climb milling: the first pass runs -X to +X. Conventional starts
    /// the other way.
    pub climb: bool,
    /// Unidirectional passes (#9902): every row runs in the same direction,
    /// retracting through clearance between rows instead of reversing.
    pub one_way: bool,
    /// Pass direction in degrees CCW from +X (#9902), in `[0, 360)`.
    pub direction_angle: f64,
    /// Extra distance (mm, >= 0) the outer rows extend past both cross-pass
    /// edges along the stepover axis (#9902), in addition to `edge_over`.
    pub stepover_overrun: f64,
    /// Turning-point blends (M11.1 A): each row-end reversal rides one
    /// tangent semicircle (a single G2/G3 move) where the legality law
    /// in `blend.rs` proves it; refused turns stay sharp and are named
    /// in the path's notes. `false` - every pre-M11.1 file - is the
    /// sharp serpentine, unchanged to the byte.
    pub blend_turns: bool,
    /// The turn's arc radius (#1759), read only with `blend_turns`:
    /// `None` is the semicircle of half the row spacing every earlier
    /// file turns on. A smaller radius turns on two quarter arcs joined
    /// by a straight step (`blend.rs`); a radius is held to
    /// `corner_arc_radius`'s door.
    pub blend_radius: Option<f64>,
    /// How a row meets a hole in the region (M13.11): lifted over at
    /// the clearance plane (the default), cut across when the hole is
    /// air, or ignored - the pre-M13.11 band serpentine. A region with
    /// no holes faces the same under every law.
    pub holes: FaceHoles,
    /// The stock top in the facer's frame, used to bound the first cut and
    /// set the feed height. This runtime value is never saved.
    pub stock_top: Option<f64>,
}

impl FaceParams {
    /// Start and exit of the unpicked raster. `None` when the numbers cannot build the band.
    pub fn automatic_corners(
        bounds: (Point2, Point2),
        tool_diameter: f64,
        stepover: f64,
        edge_over: [f64; 2],
        climb: bool,
    ) -> Option<(Point2, Point2)> {
        face_raster::automatic_corners(bounds, tool_diameter, stepover, edge_over, climb)
    }

    /// Start and exit of the unpicked raster for a region, honouring
    /// `one_way`, `direction_angle`, and `stepover_overrun` (#9902).
    #[allow(clippy::too_many_arguments)]
    pub fn automatic_corners_for(
        region: &Region,
        tool_diameter: f64,
        stepover: f64,
        edge_over: [f64; 2],
        stepover_overrun: f64,
        climb: bool,
        one_way: bool,
        direction_angle: f64,
    ) -> Option<(Point2, Point2)> {
        if face_turn::face_direction_angle_refusal(direction_angle).is_some()
            || !(stepover_overrun.is_finite() && stepover_overrun >= 0.0)
        {
            return None;
        }
        let turn = if direction_angle == 0.0 { 0.0 } else { -direction_angle.to_radians() };
        let laid = face_turn::turn_region(region, turn).ok()?;
        let bounds = laid.bounds()?;
        let (s, e) = face_raster::automatic_corners_with(
            bounds,
            tool_diameter,
            stepover,
            edge_over,
            stepover_overrun,
            climb,
            one_way,
        )?;
        Some((face_turn::turn_point(s, -turn), face_turn::turn_point(e, -turn)))
    }
}

/// Serpentine face passes over `region`. A stepdown limits the depth of
/// each cut using Top Z and the stock top. Entries rapid to a feed height
/// when the material height is known, then plunge at the requested feed.
/// A stepover wider than the tool leaves an uncut band between rows -
/// it is refused by name where the face takes more than one row (#8127;
/// `face_stepover_clears` reads the flat at the tip too), never cut with ribs
/// left standing. With `p.blend_turns` each row-end
/// step becomes a tangent semicircle with the same endpoints, bulging into
/// the overrun, where `blend.rs`'s law proves it; every refusal keeps its
/// sharp corner and rides the path's notes. Rows never change.
pub fn face(region: &Region, p: &FaceParams) -> Result<Toolpath, GenError> {
    face_led(region, p, 0.0)
}

/// [`face`] with the entry run on by `lead` past its usual radius
/// overrun, along the first row's own direction (M11.3 owed): the plunge
/// stands `lead` farther out and the first row feeds in from there. Only
/// the entry point moves - rows, reversals and the exit are [`face`]'s.
/// `lead = 0` is [`face`] to the byte; a negative or non-finite lead is
/// refused.
pub fn face_led(region: &Region, p: &FaceParams, lead: f64) -> Result<Toolpath, GenError> {
    face_over(region, p, lead, None)
}

/// [`face_led`] told where material stands above the face: `solid` is
/// that outline (M13.11), read under [`FaceHoles::CutAir`] to tell
/// an air hole (cut straight across) from an island (lifted over);
/// `None` lifts over every hole and says so in the notes. Under
/// [`FaceHoles::Lift`] `solid` is the material standing at or above
/// the face (#2437): a hole it does not touch is below the cut plane
/// and is not bridged; `None` bridges every hole. Each row is
/// clipped to keep the tool centre a radius out of every bridged hole
/// (`face_holes`), the pieces are cut in row order, and the row crosses
/// a bridged hole through the clearance plane - up, across, plunge -
/// the facer's own level link. A hole that leaves material the clipped
/// rows cannot reach (a strip narrower than the tool) is refused by
/// name, never faced short.
pub fn face_over(
    region: &Region,
    p: &FaceParams,
    lead: f64,
    solid: Option<&Region>,
) -> Result<Toolpath, GenError> {
    face_over_kept(region, p, lead, solid, None)
}

/// [`face_over`] that keeps the whole tool clear of protected items
/// (#3343): at each level the rows are cut short at the [`FaceKeep`]
/// keep-out and the facer links over it at the clearance plane. A level
/// with no row piece left would leave the face above Cut Z, so the cut is
/// refused by name with the depth reached (#3526). `None` is
/// [`face_over`] to the byte.
pub fn face_over_kept(
    region: &Region,
    p: &FaceParams,
    lead: f64,
    solid: Option<&Region>,
    keep: Option<&FaceKeep<'_>>,
) -> Result<Toolpath, GenError> {
    face_picked(region, p, lead, solid, keep, &PathPicks::default())
}

/// [`face_over_kept`] under the user's start and exit picks (#3326), in
/// the region's frame: `face_raster` orders the same rows from the start
/// corner and refuses an exit the row count cannot reach. No pick: unchanged.
pub fn face_picked(
    region: &Region,
    p: &FaceParams,
    lead: f64,
    solid: Option<&Region>,
    keep: Option<&FaceKeep<'_>>,
    picks: &PathPicks,
) -> Result<Toolpath, GenError> {
    p.validate()?;
    if !(lead.is_finite() && lead >= 0.0) {
        return Err(GenError::Invalid("the facing lead-in must be finite and not negative".into()));
    }
    if p.direction_angle != 0.0 {
        let turn = -p.direction_angle.to_radians();
        let laid = face_turn::turn_region(region, turn)?;
        let laid_solid = solid.map(|s| face_turn::turn_region(s, turn)).transpose()?;
        let laid_picks = face_turn::turn_picks(picks, turn);
        let laid_at = |z: f64| -> Result<Region, GenError> {
            match keep {
                Some(k) => face_turn::turn_region(&(k.at)(z)?, turn),
                None => Ok(Region::empty()),
            }
        };
        let laid_keep = keep.map(|k| FaceKeep { names: k.names.clone(), at: &laid_at });
        let flat = FaceParams { direction_angle: 0.0, ..*p };
        let path = face_picked(&laid, &flat, lead, laid_solid.as_ref(), laid_keep.as_ref(), &laid_picks)
            .map_err(|e| face_turn::turn_refusal(e, -turn))?;
        return face_turn::turn_path(path, -turn);
    }
    let Some((lo, hi)) = region.bounds() else {
        return Err(GenError::Empty(
            "empty footprint: the area to face has no outline. Pick a stock or a region that has area.".into(),
        ));
    };
    let r = p.tool_diameter * 0.5;
    let mut ys = super::face_rows::face_rows(lo.y, hi.y, p)?;
    super::face_rows::rows_clear(ys.len(), p, p.tool_diameter)?; // #8127: never a rib between two rows
    let zs = levels(p)?;

    // Rows are the same at every level, so the reversal plan is too:
    // decided once, its refusals stated once.
    let (mut turns, blend_notes) = plan_reversals(&ys, r, p.blend_turns, p.blend_radius);
    // #3326: the picks order the rows; the rows themselves never change.
    let raster = face_raster::plan(picks, (lo, hi), ys.len(), p.climb, p.one_way, p.cut_z)?;
    raster.order(&mut ys, &mut turns);
    // #10405: clip each scanline to the region polygon (expanded by tool radius
    // for full coverage and clean entry/exit), matching `[lo.x - r, hi.x + r]`
    // on axis-aligned rectangles while trimming rotated/non-rectangular corners.
    let spans = super::face_rows::row_spans(region, (lo, hi), &ys, r);
    // The rows' extents and their pieces around the bridged holes,
    // decided once like the reversals: a hole-free region keeps every
    // row whole, to the same numbers.
    let bridged = face_holes::forbidden(region, p.holes, solid, r)?;
    let (forbidden, hole_note) = (bridged.grown, bridged.note);
    let mut rows = raster.rows(&ys, &spans, lead);
    if p.blend_turns && !p.one_way {
        for i in 0..rows.len().saturating_sub(1) {
            if turns.get(i).copied().flatten().is_some() {
                let aligned = if raster.forward(i) { rows[i].2.max(rows[i + 1].1) } else { rows[i].2.min(rows[i + 1].1) };
                rows[i].2 = aligned;
                rows[i + 1].1 = aligned;
            }
        }
    }
    let pieces: Vec<Vec<(f64, f64)>> =
        rows.iter().map(|&(y, a, b)| face_holes::pieces(&forbidden, y, a, b)).collect();
    // Two bridged holes closer than the tool leave the strip between
    // them standing, with no row piece to cut it: refused by name.
    // Material beside a hole that only a tangent row would reach is the
    // rows' own limit (rows never change), stated in the notes -
    // visible, never silent.
    let mut unfaced = None;
    if !forbidden.is_empty() {
        if let Some((y, gap, x)) = face_holes::narrow_gap(&bridged.holes, &rows, &pieces, p.tool_diameter) {
            return Err(GenError::invalid_at(
                format!(
                    "two holes stand {gap:.2} mm apart on the row at Y={y:.2}, no wider than the {:.3} mm tool: the strip between them would stay standing - use a smaller tool, or, if no earlier operation has cut these holes yet, set the Face holes law to \"through\" (Holes: Cut straight through)",
                    p.tool_diameter
                ),
                Point3::new(x, y, p.cut_z),
            ));
        }
        unfaced = face_holes::uncut(region, &rows, &pieces, r)?;
    }
    let entry = pieces.iter().flatten().next().map(|&(x, _)| x).or(rows.first().map(|row| row.1)).unwrap_or(lo.x - r);
    // The approach (#690): every mill op opens with a rapid to its start
    // on the clearance plane, so the post's first motion after the tool
    // call is a G00 there - never a feed from wherever the tool change
    // left the spindle. Facing starts the cursor where the others do.
    let mut b = PathBuilder::approached(Point3::new(0.0, 0.0, p.clearance_z));
    for n in blend_notes.into_iter().chain(raster.note.clone()) {
        b.note(n);
    }
    if let Some(n) = hole_note {
        b.note(n);
    }
    if let Some(area) = unfaced {
        b.note(format!(
            "the rows leave {area:.2} mm^2 beside the bridged holes unfaced - no row runs tangent to them; a smaller stepover, or cutting through the holes, reaches it"
        ));
    }
    if p.top_z.is_none() && zs.len() > 1 {
        b.note("facing staged from the stock top by the stepdown: no Top Z was set, so the stock top is the first level's top");
    }
    let mut lifted = false;
    let mut tally = face_keep::Tally::default();
    crate::progress::expect(zs.len()); // #6956: one progress step per level
    let mut previous: Option<(f64, face_keep::Level<'_>)> = None;
    for z in zs {
        crate::cancel::check()?; // #6956: a cancelled job stops at the next level
        // #3343: the rows of this level, cut short at the protected keep-out.
        let Some(lv) = face_keep::level(keep, z, previous.as_ref().map(|(_, l)| l), &rows, &pieces, (entry, ys[0]), &mut tally)? else {
            previous = None;
            continue;
        };
        raster.held(&rows, &lv.pieces, z)?; // #3326: the picks, on the cut rows
        let (ex, ey) = lv.start;
        let above = lv.cleared_above(previous.as_ref())?;
        let stop = feed_stop(p, z, above);
        if tally.levels > 1 {
            // New material is engaged from the air, never from under:
            // lift to clearance and re-enter above the row's start.
            let at = b.at();
            b.push(MoveKind::Rapid, Point3::new(at.x, at.y, p.clearance_z), None);
        }
        b.push(MoveKind::Rapid, Point3::new(ex, ey, p.clearance_z), None);
        drop_to(&mut b, Point3::new(ex, ey, z), p, stop);
        let (whole, pieces) = (&pieces, lv.pieces.as_ref());
        for (i, y) in ys.iter().enumerate() {
            let (forward, ccw) = (raster.forward(i), raster.ccw(i));
            let end_x = rows[i].2;
            for &(x0, x1) in &pieces[i] {
                // Across a bridged hole or a keep-out: the level link, through
                // clearance. #3527: only a hole's lift is the holes' note.
                lifted |= face_holes::parts(&whole[i], b.at().x, x0);
                link(&mut b, Point3::new(x0, *y, z), p, stop);
                b.push(MoveKind::Feed, Point3::new(x1, *y, z), Some(p.feed));
            }
            if let Some(&y1) = ys.get(i + 1) {
                if p.one_way {
                    if let Some(&(x0, _)) = pieces[i + 1].first() {
                        link(&mut b, Point3::new(x0, y1, z), p, stop);
                    }
                    continue;
                }
                let next_start = rows[i + 1].1;
                let to = Point3::new(next_start, y1, z);
                let at = b.at();
                let next_whole = pieces[i + 1].first().is_some_and(|&(x0, _)| x0 == next_start);
                let hole_step = !face_holes::step_clear(&forbidden, end_x, *y, next_start, y1);
                if at.x != end_x || at.y != *y || !next_whole || hole_step || !lv.step_clear(end_x, *y, next_start, y1) {
                    // A hole or a keep-out took the row's end or the next
                    // row's start, or the step crosses a hole/keep-out: no
                    // reversal to ride, the link takes the tool over.
                    lifted |= hole_step || face_holes::takes_step(whole, i, end_x, next_start);
                    if let Some(&(x0, _)) = pieces[i + 1].first() {
                        link(&mut b, Point3::new(x0, y1, z), p, stop);
                    }
                } else if (end_x - next_start).abs() <= 1e-9 && let Some(turn) = turns.get(i).copied().flatten() {
                    // Blended reversal: the step's own endpoints, one
                    // semicircle bulging away from the footprint - a
                    // left (ccw) turn off a +X row that steps up, a
                    // right (cw) one off -X (`face_raster`).
                    match turn {
                        Turn::Semicircle => {
                            let center = Point2::new(end_x, (*y + y1) * 0.5);
                            b.push_arc(MoveKind::Feed, to, Some(p.feed), center, ccw);
                        }
                        // #1759: two quarter arcs of the radius asked
                        // for, the straight step between them `rho`
                        // farther out than the sharp step stood.
                        Turn::Corners(rho) => {
                            let out = end_x + if forward { rho } else { -rho };
                            let (c0, c1) = (Point2::new(end_x, *y + raster.step(rho)), Point2::new(end_x, y1 - raster.step(rho)));
                            b.push_arc(MoveKind::Feed, Point3::new(out, c0.y, z), Some(p.feed), c0, ccw);
                            b.push(MoveKind::Feed, Point3::new(out, c1.y, z), Some(p.feed));
                            b.push_arc(MoveKind::Feed, to, Some(p.feed), c1, ccw);
                        }
                    }
                } else {
                    b.push(MoveKind::Feed, to, Some(p.feed));
                }
            }
        }
        previous = Some((z, lv));
    }
    if lifted && !forbidden.is_empty() {
        b.note("facing rows lifted over the region's holes at the clearance plane");
    }
    for n in tally.finish(keep)? {
        b.note(n);
    }
    let at = b.at();
    b.push(MoveKind::Rapid, Point3::new(at.x, at.y, p.clearance_z), None);

    let path = b.finish();
    if !path.all_finite() {
        return Err(GenError::Invalid("path left the finite horizon".into()));
    }
    Ok(path)
}
