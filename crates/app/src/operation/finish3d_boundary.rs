//! The 3D Finish raster dispatch for the boundary pass (#5591) and the
//! picked start and exit corners (#3329), with the cover law asked again
//! after the area clip.
//!
//! Provenance: our own wiring of the operation's params to the motion
//! crate's planners; a finishing pass along the machining boundary is the
//! textbook vocabulary of any CAM manual's 3D finishing chapter. No vendor
//! material consulted.

use std::cell::Cell;

use super::finish_clip::Edges;
use super::finish_links::LinkCeiling;
use super::*;
use crate::cl::{MoveKind, SpindleChange, Toolpath};
use crate::geometry::Triangle;

/// What `certify` needs to check whether the post-clip / certified link
/// between the boundary pass and the first raster line retracted.
#[derive(Clone, Copy, Debug)]
pub(super) struct LinkInfo {
    pass_len: f64,
    last_pass: Point2,
    first_raster: Point2,
}

/// The boundary pass is on for these params.
pub(super) fn on(params: &OpParams) -> bool {
    matches!(params, OpParams::Finish3D { boundary_pass: true, .. })
}

/// #6684: the boundary pass's own rpm, read only with the pass on.
pub(super) fn rpm(params: &OpParams) -> Option<f64> {
    match params {
        OpParams::Finish3D { boundary_pass: true, boundary_rpm, .. } => *boundary_rpm,
        _ => None,
    }
}

/// The Parallel raster with the boundary pass, or with the picked corners
/// of `seam` (their ends go to `seamed_ends`). The boundary pass rides the
/// plain Parallel raster: a start or exit pick would move the corner it
/// starts at, so the two together are refused by name. `clip` is the
/// centre area that the path is clipped to below, when one exists.
#[allow(clippy::too_many_arguments)] // raster dispatch plus the two result cells
pub(super) fn raster(
    params: &OpParams,
    drive: &[Triangle],
    fp: &Finish3DParams,
    direction_angle: f64,
    seam: &finishing3d::RasterSeam,
    seamed_ends: &Cell<Option<finishing3d::RasterEnds>>,
    link_info: &Cell<Option<LinkInfo>>,
    clip: Option<&Region>,
) -> Result<Toolpath, GenError> {
    let OpParams::Finish3D { feed, boundary_pass, boundary_feed, .. } = params else {
        return Err(GenError::Invalid("3D Finish params expected".into()));
    };
    if *boundary_pass && !seam.is_empty() {
        return Err(GenError::Invalid(
            "the 3D Finish boundary pass starts at the raster's own first corner - clear the start and exit points, or turn the boundary pass off".into(),
        ));
    }
    if *boundary_pass {
        let feed = boundary_feed.unwrap_or(*feed);
        let (t, plan) = finishing3d::parallel_with_boundary_plan(drive, fp, direction_angle, feed, rpm(params).is_some())?;
        // The clip below may cut the pass and the lines: the cover law is asked again of what it leaves.
        let info = match clip {
            Some(c) => cover(&plan, c)?,
            None => plan.link_info(None).map(|(pass_len, last_pass, first_raster)| LinkInfo {
                pass_len,
                last_pass,
                first_raster,
            }),
        };
        link_info.set(info);
        return Ok(t);
    }
    link_info.set(None);
    let (t, ends) = finishing3d::finish_seamed(drive, fp, direction_angle, seam)?;
    seamed_ends.set(ends);
    Ok(t)
}

/// Certify internal hops against simulated prior stock, then keep the
/// boundary-pass link note truthful to what `clip_path` and `certify`
/// left between the pass and the first raster line. #6684: a stated
/// boundary `rpm` then changes the spindle speed at the pass's first
/// cutting move and back to the operation's own after the pass's retract,
/// off the surface - on the moves that are final here.
#[allow(clippy::too_many_arguments)] // the certify inputs plus the pass's rpm
pub(super) fn certify(
    ceil: &LinkCeiling<'_>,
    path: Toolpath,
    drive: &[Triangle],
    fp: &Finish3DParams,
    clip: Option<&Region>,
    info: Option<LinkInfo>,
    rpm: Option<f64>,
) -> Result<Toolpath, GenError> {
    // #6684: with the pass's own rpm, the hop from the pass to the first
    // line stays a retract over prior stock too: the change back stands on it.
    let keep = rpm.and(info).and_then(|info| last_pass_move(&path, info));
    let mut path = ceil.certify_keeping(path, drive, fp, clip, keep);
    let last = info.and_then(|info| last_pass_move(&path, info));
    if let (Some(info), Some(last)) = (info, last) {
        reconcile_link_note(&mut path, info, last);
    }
    if let Some(rpm) = rpm {
        path.spindle = spindle_changes(&path, rpm, info.zip(last))?;
    }
    Ok(path)
}

/// The spindle changes of a boundary pass at `rpm` whose last move is
/// `last`: the pass's speed before its first cutting move, the
/// operation's own after the pass's retract ([`off_surface`]). Refused by
/// name when the pass cannot be found in the moves - its speed would run
/// on into the raster - or when it links to the first line without a
/// retract: the change and its dwell would then stand on the surface.
fn spindle_changes(path: &Toolpath, rpm: f64, pass: Option<(LinkInfo, usize)>) -> Result<Vec<SpindleChange>, GenError> {
    let refuse = |why: &str| {
        GenError::Invalid(format!("the 3D Finish boundary pass rpm: {why} - clear the boundary rpm (the pass then runs at the tool's speed)"))
    };
    let first = path.moves.iter().position(|m| m.kind != MoveKind::Rapid).ok_or_else(|| refuse("the path has no cutting move"))?;
    let (info, last) = pass.ok_or_else(|| refuse("the end of the pass is not found in the path"))?;
    let mut out = vec![SpindleChange::before(&path.moves, first, Some(rpm)).ok_or_else(|| refuse("the rpm is not a speed"))?];
    let back = off_surface(path, info, last)
        .ok_or_else(|| refuse("the pass links to the first raster line without a retract, so the speed would change on the surface"))?;
    if let Some(back) = SpindleChange::before(&path.moves, back, None) {
        out.push(back);
    }
    Ok(out)
}

/// The index of the first move after the boundary pass that starts off
/// the surface: the move after the first rapid past the pass's `last`
/// cutting move (a rapid never ends in the material), or a plunge that
/// comes first (a plunge starts in air) - the retract that
/// [`reconcile_link_note`] reads. `None` when the first raster line is
/// cut before either - a straight link.
fn off_surface(path: &Toolpath, info: LinkInfo, last: usize) -> Option<usize> {
    for (idx, m) in path.moves.iter().enumerate().skip(last + 1) {
        if m.kind == MoveKind::Rapid {
            return Some(idx + 1);
        }
        if m.kind == MoveKind::Plunge {
            return Some(idx);
        }
        if m.kind == MoveKind::Feed
            && (m.from.x - info.first_raster.x).hypot(m.from.y - info.first_raster.y) < 1e-4
            && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-6
        {
            return None;
        }
    }
    // The path ends after the pass: no move runs at the pass's speed after it.
    Some(path.moves.len())
}

/// The index of the boundary pass's last cutting move in `path`.
fn last_pass_move(path: &Toolpath, info: LinkInfo) -> Option<usize> {
    let mut acc = 0.0;
    for (idx, m) in path.moves.iter().enumerate() {
        if m.kind == MoveKind::Feed {
            acc += (m.to.x - m.from.x).hypot(m.to.y - m.from.y);
            if acc >= info.pass_len - 1e-4
                && (m.to.x - info.last_pass.x).hypot(m.to.y - info.last_pass.y) < 1e-4
            {
                return Some(idx);
            }
        }
    }
    None
}

fn reconcile_link_note(path: &mut Toolpath, info: LinkInfo, start: usize) {
    let mut retracted = None;
    for m in &path.moves[start + 1..] {
        if m.kind == MoveKind::Rapid || m.kind == MoveKind::Plunge {
            retracted = Some(true);
            break;
        }
        if m.kind == MoveKind::Feed
            && (m.from.x - info.first_raster.x).hypot(m.from.y - info.first_raster.y) < 1e-4
            && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-6
        {
            retracted = Some(false);
            break;
        }
    }
    let Some(retracted) = retracted else { return };
    const STRAIGHT: &str = ", linked to the first line without a retract";
    const RETRACT: &str = "; the link to the first line retracts (no clear straight route)";
    // #6684: the retract that the pass's own rpm asked for keeps its reason.
    const FOR_RPM: &str = "; the link to the first line retracts (the pass's own spindle speed changes in air)";
    for note in &mut path.notes {
        if note.starts_with("3D Finish boundary pass:") {
            let for_rpm = note.ends_with(FOR_RPM);
            let base = note
                .strip_suffix(STRAIGHT)
                .or_else(|| note.strip_suffix(RETRACT))
                .or_else(|| note.strip_suffix(FOR_RPM))
                .unwrap_or(note);
            let suffix = match (retracted, for_rpm) {
                (true, true) => FOR_RPM,
                (true, false) => RETRACT,
                (false, _) => STRAIGHT,
            };
            *note = format!("{base}{suffix}");
        }
    }
}

/// The boundary pass held to its lines again after the clip to `allow`.
/// The plan's pass and lines are cut by the clip's own segment law
/// ([`Edges::clip`]), so they are the cuts that `finish_clip::clip_path`
/// keeps. What is left of the pass must cover what is left of the lines,
/// the ends that the clip makes included, or the operation is refused by
/// name.
pub(super) fn cover(plan: &finishing3d::BoundaryPlan, allow: &Region) -> Result<Option<LinkInfo>, GenError> {
    let edges = Edges::of(allow);
    let keep = |a: Point2, b: Point2| -> Vec<(Point2, Point2)> {
        let pieces = edges.clip(allow, Point3::new(a.x, a.y, 0.0), Point3::new(b.x, b.y, 0.0));
        pieces.into_iter().map(|(p, q)| (Point2::new(p.x, p.y), Point2::new(q.x, q.y))).collect()
    };
    if let Some(why) = plan.uncovered_within(&keep) {
        return Err(GenError::Invalid(why));
    }
    Ok(plan.link_info(Some(&keep)).map(|(pass_len, last_pass, first_raster)| LinkInfo {
        pass_len,
        last_pass,
        first_raster,
    }))
}

#[cfg(test)]
#[path = "finish_window_tests.rs"]
mod window_tests;
