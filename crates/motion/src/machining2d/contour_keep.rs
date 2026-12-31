//! #10214: a closed chain's contour that stays clear of the other closed
//! contours of its drawing. The contour is planned as before and its path is
//! read against those walls. Only a path that enters one is planned again, with
//! the walls fenced out of the air its entry, leads and links may use. A path
//! that still enters a wall is refused by the name of the wall.
//!
//! Provenance: our own design (docs/decisions/10214-entry-clear-of-islands.md)
//! over the existing region offsets and wall check. No vendor material consulted.

use camcraft_sim::verify::AvoidSpec;

use crate::cl::{Move, MoveKind, Toolpath};
use crate::geo2d::{Loop, Point2, Region, overlap::bounds, segments_cross};
use crate::geometry::Point3;

use super::contour::{ContourParams, PreparedBand, Side};
use super::contour_avoid::contour_avoid_kept;
use super::contour_chain_room::{SidedWall, sided_chain_path_clear};
use super::contour_parts::closed_contour;
use super::contour_region::contour_kept;
use super::face::GenError;

/// What the fence adds to the tool radius, over the chords of the walls (mm).
const FENCE_PAD: f64 = 0.02;
/// A wall that stands less than this in the air of a cut is the cut's own wall
/// drawn twice, or an edge that the two contours share (mm).
const SAME_WALL: f64 = 0.05;
/// The chords of an arc where two feeds are read for a crossing (mm).
const CHORD: f64 = 0.005;

/// One other contour of the drawing: its closed walk, or its lines when it is broken, and its box.
#[derive(Clone, Debug)]
pub struct KeepWall {
    wall: SidedWall,
    /// The lines of a broken outline (#10249); its `wall` has no points then.
    pub(super) broken: Option<Vec<Vec<Point2>>>,
    lo: Point2,
    hi: Point2,
}

impl KeepWall {
    /// The wall of a closed contour. `pts` need not repeat the first point;
    /// `error` bounds how far its chords stand from the drawn curve.
    #[must_use]
    pub fn closed(label: String, mut pts: Vec<Point2>, error: f64) -> Self {
        if let (Some(&first), Some(&last)) = (pts.first(), pts.last())
            && (first.x != last.x || first.y != last.y)
        {
            pts.push(first);
        }
        let (lo, hi) = bounds(&pts);
        Self { wall: SidedWall { label, pts, error }, broken: None, lo, hi }
    }

    /// The wall of an outline that is not one closed walk: each of its `lines` is a wall.
    #[must_use]
    pub fn broken(label: String, lines: Vec<Vec<Point2>>, error: f64) -> Self {
        let (lo, hi) = bounds(&lines.concat());
        Self { wall: SidedWall { label, pts: Vec::new(), error }, broken: Some(lines), lo, hi }
    }

    fn region(&self) -> Result<Region, GenError> {
        Ok(Region::new(vec![Loop::new(self.wall.pts.clone())?])?)
    }

    /// Does a cut of `path` come nearer than `d` to the box of the wall?
    fn is_near(&self, path: &Toolpath, d: f64) -> bool {
        path.moves.iter().any(|m| m.kind != MoveKind::Rapid && self.near(m, d))
    }

    /// Does the box of `m` come nearer than `d` to the box of the wall?
    fn near(&self, m: &Move, d: f64) -> bool {
        // An arc leaves the box of its ends by less than its diameter.
        let d = d + m.arc.map_or(0.0, |arc| 2.0 * arc.radius_sweep(m.from, m.to).0);
        m.from.x.min(m.to.x) - d <= self.hi.x && m.from.x.max(m.to.x) + d >= self.lo.x
            && m.from.y.min(m.to.y) - d <= self.hi.y && m.from.y.max(m.to.y) + d >= self.lo.y
    }
}

/// The walls that one cut keeps clear of. `own` is the place of the cut's own
/// contour in `walls`, if it is there: it saves the work to read it, no more.
#[derive(Clone, Copy, Debug, Default)]
pub struct KeepClear<'a> {
    pub walls: &'a [KeepWall],
    pub own: Option<usize>,
}

impl<'a> KeepClear<'a> {
    fn others(self) -> impl Iterator<Item = &'a KeepWall> {
        self.walls.iter().enumerate().filter(move |(i, _)| self.own != Some(*i)).map(|(_, wall)| wall)
    }
}

/// What a second plan takes out of the air of a cut: the walls near it, and the
/// feeds of the chains that are cut before it.
#[derive(Default)]
pub(super) struct Fence<'a> {
    walls: Vec<&'a KeepWall>,
    cuts: Vec<(Point2, Point2)>,
}

/// [`closed_contour`] that stays clear of `keep`. A path that is clear as it
/// stands is returned as it stands.
pub fn closed_contour_clear(
    region: &Region,
    p: &ContourParams,
    avoid: Option<&AvoidSpec>,
    keep: KeepClear<'_>,
) -> Result<Toolpath, GenError> {
    let path = closed_contour(region, p, avoid)?;
    match entered(&path, region, p, keep)? {
        Some(_) => plan_again(&path, region, p, avoid, keep, Vec::new()),
        None => Ok(path),
    }
}

/// `path`, or the same cut with its leads and links clear of the feeds of
/// `before`, the chains that are cut before it. Two feeds that cross at one
/// depth hold the post, so a cut with no such room keeps its path and its hold.
/// Only a cut with a wall of `keep` in its air is planned again.
pub fn clear_of_cuts(
    path: Toolpath,
    region: &Region,
    p: &ContourParams,
    avoid: Option<&AvoidSpec>,
    keep: KeepClear<'_>,
    before: &[Move],
) -> Result<Toolpath, GenError> {
    if keep.walls.is_empty() {
        return Ok(path);
    }
    let cuts = feeds_near(&path, before);
    if !crosses_any(&path, &cuts) {
        return Ok(path);
    }
    let edge = air_edge(region, p.side)?;
    let mut beside = false;
    for wall in keep.others() {
        beside = beside || in_the_air(&edge, p.side, wall)?;
    }
    if !beside {
        return Ok(path);
    }
    let flat = cuts.iter().map(|(a, b)| (Point2::new(a.x, a.y), Point2::new(b.x, b.y))).collect();
    match plan_again(&path, region, p, avoid, keep, flat) {
        Ok(next) if !crosses_any(&next, &cuts) => Ok(next),
        Err(GenError::Cancelled) => Err(GenError::Cancelled),
        _ => Ok(path),
    }
}

/// The second plan of the cut of `path`, with the walls near it fenced off. Each
/// near wall counts, not only the one that the path entered: the new entry must
/// not go from one wall into the next.
fn plan_again(
    path: &Toolpath,
    region: &Region,
    p: &ContourParams,
    avoid: Option<&AvoidSpec>,
    keep: KeepClear<'_>,
    cuts: Vec<(Point2, Point2)>,
) -> Result<Toolpath, GenError> {
    let mut fence = Fence { walls: Vec::new(), cuts };
    let edge = air_edge(region, p.side)?;
    for wall in keep.others() {
        if wall.is_near(path, 2.0 * p.tool_diameter) && in_the_air(&edge, p.side, wall)? {
            fence.walls.push(wall);
        }
    }
    let next = match avoid {
        Some(spec) => contour_avoid_kept(region, p, spec, &fence),
        None => contour_kept(region, p, &fence),
    }?;
    match entered(&next, region, p, keep)? {
        Some(error) => Err(error),
        None => Ok(next),
    }
}

/// The refusal for the first wall that `path` enters.
fn entered(path: &Toolpath, region: &Region, p: &ContourParams, keep: KeepClear<'_>) -> Result<Option<GenError>, GenError> {
    let mut edge = None;
    for wall in keep.others().filter(|wall| wall.is_near(path, p.tool_diameter * 0.5)) {
        let edge = match &edge {
            Some(edge) => edge,
            None => edge.insert(air_edge(region, p.side)?),
        };
        let lines = lines_in_the_air(edge, p.side, wall)?;
        if lines.is_empty() {
            continue;
        }
        let error = match enters(path, wall, &lines, p) {
            Some(error) => Some(error),
            // A contour round some of the parts of one cut has a good side for each of them.
            None if parts_apart(wall, region, p.side)? => None,
            None => dives(path, &taken(wall, &lines, 0.0, region, p)?, p),
        };
        if let Some(error) = error {
            let repair = if wall.broken.is_some() { "repair that outline in the drawing, " } else { "" };
            return Ok(Some(error.without_ghost().map_msg(|_| {
                format!(
                    "the cut has no room beside {}: the entry, a lead, a link or the pass itself would cut into that contour - \
                     {repair}use a smaller tool, a shorter lead or a different entry, or take that contour out of the drawing if nothing stays there",
                    wall.wall.label
                )
            }).with_ghost_moves(&path.moves)));
        }
    }
    Ok(None)
}

/// The chords of the feeds of `before` that the box of `path` meets.
fn feeds_near(path: &Toolpath, before: &[Move]) -> Vec<(Point3, Point3)> {
    let own = path.moves.iter().filter(|m| m.kind != MoveKind::Rapid).flat_map(|m| m.segments3(CHORD));
    let walk: Vec<Point2> = own.flat_map(|(a, b)| [Point2::new(a.x, a.y), Point2::new(b.x, b.y)]).collect();
    let all = KeepWall::closed(String::new(), walk, 0.0);
    before.iter().filter(|m| m.kind != MoveKind::Rapid && all.near(m, 0.0)).flat_map(|m| m.segments3(CHORD)).collect()
}

/// Does a feed of `path` cross one of `cuts` at a depth that they share?
fn crosses_any(path: &Toolpath, cuts: &[(Point3, Point3)]) -> bool {
    let flat = |p: Point3| Point2::new(p.x, p.y);
    path.moves.iter().filter(|m| m.kind != MoveKind::Rapid).flat_map(|m| m.segments3(CHORD)).any(|(a, b)| {
        cuts.iter().any(|&(c, d)| {
            a.z.min(b.z) <= c.z.max(d.z) && c.z.min(d.z) <= a.z.max(b.z) && segments_cross(flat(a), flat(b), flat(c), flat(d))
        })
    })
}

/// The refusal of a path that comes nearer to `lines`, the lines of `wall`, than
/// the tool radius, in the material.
fn enters(path: &Toolpath, wall: &KeepWall, lines: &[Vec<Point2>], p: &ContourParams) -> Option<GenError> {
    let distance = p.tool_diameter * 0.5;
    let near = path.moves.iter().filter(|m| m.kind != MoveKind::Rapid && wall.near(m, distance)).cloned().collect();
    let walls: Vec<SidedWall> = lines.iter().map(|pts| SidedWall { pts: pts.clone(), ..wall.wall.clone() }).collect();
    sided_chain_path_clear(&Toolpath::new(near), &walls, distance, p.links.approach.entry_top(p.top_z)).err()
}

/// The refusal of a path that is clear of the lines of a contour and still cuts
/// in it: a plunge in the middle of a large island, that goes up again (#10249).
fn dives(path: &Toolpath, taken: &Region, p: &ContourParams) -> Option<GenError> {
    let top = p.links.approach.entry_top(p.top_z);
    let cuts = path.moves.iter().filter(|m| m.kind != MoveKind::Rapid).flat_map(|m| [m.from, m.to]);
    let at = cuts.filter(|at| at.z <= top).find(|at| taken.contains(Point2::new(at.x, at.y)))?;
    Some(GenError::invalid_at(String::new(), at))
}

/// The edge that parts the air of a cut of `region` from the rest, a little into
/// the air. What stands on the cut's own wall is not in the air: the same wall
/// drawn a second time.
fn air_edge(region: &Region, side: Side) -> Result<Region, GenError> {
    Ok(region.offset(if side == Side::Inside { -SAME_WALL } else { SAME_WALL })?)
}

/// Does `wall` stand in the air of a cut, where its entry and its leads go? A
/// hole of the kept part does not. `edge` is the [`air_edge`] of the cut.
fn in_the_air(edge: &Region, side: Side, wall: &KeepWall) -> Result<bool, GenError> {
    Ok(!lines_in_the_air(edge, side, wall)?.is_empty())
}

/// The lines of `wall` that stand in the air: all of a closed contour or none of
/// it, and the stretches of a broken outline.
fn lines_in_the_air(edge: &Region, side: Side, wall: &KeepWall) -> Result<Vec<Vec<Point2>>, GenError> {
    let Some(lines) = &wall.broken else {
        let other = wall.region()?;
        let is_in = if side == Side::Inside {
            // A contour round all of the air has no wall in it.
            !edge.intersect(&other)?.is_empty() && !edge.difference(&other)?.is_empty()
        } else {
            !other.difference(edge)?.is_empty()
        };
        return Ok(if is_in { vec![wall.wall.pts.clone()] } else { Vec::new() });
    };
    let mut out = Vec::new();
    for line in lines {
        out.extend(edge.clip_polyline(line, side == Side::Inside)?);
    }
    Ok(out)
}

/// Where the axis of the tool may not be for `wall`: in it and nearer to it than
/// `d`. When the cut stands in the contour, for example in a window, that is all
/// outside of it. `lines` are its [`lines_in_the_air`]; `kept` is what the cut
/// goes round.
fn taken(wall: &KeepWall, lines: &[Vec<Point2>], d: f64, kept: &Region, p: &ContourParams) -> Result<Region, GenError> {
    if wall.broken.is_none() {
        let solid = wall.region()?;
        return if p.side != Side::Inside && surrounds(&solid, kept) {
            outside_of(&solid.offset(-d)?, wall, p)
        } else {
            Ok(solid.offset(d)?)
        };
    }
    // The lines have no inside of their own: it is what stands between them.
    let mut solid = Region::sweep(lines, d.max(FENCE_PAD))?;
    for hollow in solid.clone().loops().iter().filter(|l| !l.is_ccw()) {
        let hollow = Region::new(vec![hollow.clone()])?;
        solid = if p.side != Side::Inside && surrounds(&hollow, kept) {
            solid.union(&outside_of(&hollow, wall, p)?)?
        } else {
            solid.union(&hollow)?
        };
    }
    Ok(solid)
}

/// Take the tool radius round each wall, and each feed of `fence`, out of the air of `band`: out of the
/// region that the inside cut stays in, or into the region that the outside
/// cut stays out of. The rings of the band stay as they are.
pub(super) fn fence_band(band: &mut PreparedBand, region: &Region, p: &ContourParams, fence: &Fence<'_>) -> Result<(), GenError> {
    let d = p.tool_diameter * 0.5 + FENCE_PAD;
    let mut fenced = Vec::new();
    if !fence.walls.is_empty() {
        let edge = air_edge(region, p.side)?;
        for wall in &fence.walls {
            fenced.push(taken(wall, &lines_in_the_air(&edge, p.side, wall)?, d, &band.center, p)?);
        }
    }
    for &(a, b) in &fence.cuts {
        fenced.push(strip(a, b)?);
    }
    for solid in &fenced {
        band.center = if p.side == Side::Inside { band.center.difference(solid)? } else { band.center.union(solid)? };
    }
    Ok(())
}

/// A thin box round the chord `a`-`b`.
fn strip(a: Point2, b: Point2) -> Result<Region, GenError> {
    let len = (b.x - a.x).hypot(b.y - a.y);
    let (ux, uy) = if len > 0.0 { ((b.x - a.x) / len * FENCE_PAD, (b.y - a.y) / len * FENCE_PAD) } else { (FENCE_PAD, 0.0) };
    let at = |p: Point2, along: f64, side: f64| Point2::new(p.x + along * ux - side * uy, p.y + along * uy + side * ux);
    Ok(Region::new(vec![Loop::new(vec![at(a, -1.0, -1.0), at(b, 1.0, -1.0), at(b, 1.0, 1.0), at(a, -1.0, 1.0)])?])?)
}

/// Does `wall` go round some of the kept parts of an outside cut, and not round the others?
fn parts_apart(wall: &KeepWall, kept: &Region, side: Side) -> Result<bool, GenError> {
    let outers: Vec<&Loop> = kept.loops().iter().filter(|l| l.is_ccw()).collect();
    if side == Side::Inside || outers.len() < 2 {
        return Ok(false);
    }
    // The box of a broken outline is enough to say that it is round none of them, or round all.
    let solid = match &wall.broken {
        Some(_) => box_round(wall, SAME_WALL)?,
        None => wall.region()?,
    };
    let within = outers.iter().filter(|l| l.points().iter().filter(|p| solid.contains(**p)).count() * 2 > l.points().len()).count();
    Ok(within > 0 && within < outers.len())
}

/// Does `solid` go round the kept region `center`, which the tool radius grew?
fn surrounds(solid: &Region, center: &Region) -> bool {
    center.loops().iter().max_by(|a, b| a.area().total_cmp(&b.area()))
        .is_some_and(|outer| outer.points().iter().filter(|p| solid.contains(**p)).count() * 2 > outer.points().len())
}

/// All that is not `room`, in a box that no lead of the cut leaves.
fn outside_of(room: &Region, wall: &KeepWall, p: &ContourParams) -> Result<Region, GenError> {
    let far = 100.0 * p.tool_diameter + (wall.hi.x - wall.lo.x).max(wall.hi.y - wall.lo.y);
    Ok(box_round(wall, far)?.difference(room)?)
}

/// The box of `wall`, and `far` more on each side.
fn box_round(wall: &KeepWall, far: f64) -> Result<Region, GenError> {
    let (a, b) = (Point2::new(wall.lo.x - far, wall.lo.y - far), Point2::new(wall.hi.x + far, wall.hi.y + far));
    Ok(Region::new(vec![Loop::new(vec![a, Point2::new(b.x, a.y), b, Point2::new(a.x, b.y)])?])?)
}
