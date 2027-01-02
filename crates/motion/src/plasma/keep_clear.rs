//! Unpicked drawing contour keep-out for Plasma Profile (#10293).
//!
//! Every pierce, lead, cut and corner loop of a picked contour stays half of
//! the kerf clear of every other closed contour and open outline of its drawing.
//! A closed contour that encloses the picked cut acts as a wall ribbon
//! (`Region::sweep` along its perimeter) rather than a filled interior; any
//! other closed contour blocks its interior grown by half the kerf, and an
//! open outline blocks its swept polyline ribbon.
//!
//! Provenance: clean-room 2D buffering and polyline sweeping over `geo2d`;
//! no vendor material consulted.

use crate::cl::{ContourRole, Toolpath};
use crate::geo2d::{point_segment_distance, Loop, Point2, Region};
use crate::machining2d::GenError;
use crate::sheet::laws::kerf_law;
use crate::sheet::lead::{clear, lead, LeadAsk};
use crate::sheet::nest::Contour;
use crate::sheet::ring::dist;
use crate::sheet::start::edge_lead;
use crate::sheet::{Lit, Voice};

use super::roles::ForbiddenMap;

/// An unpicked closed contour or open outline of a DXF drawing (#10293).
#[derive(Clone, Debug)]
pub struct KeepClearContour {
    pub label: String,
    pub pts: Vec<Point2>,
    pub closed: bool,
}

/// Built forbidden region for one unpicked contour relative to one cut contour.
#[derive(Clone)]
pub(super) struct ContourKeepOut {
    pub label: String,
    pub region: Region,
}

/// Per-contour named obstacles and the combined forbidden map (`base` U obstacles).
pub(super) struct KeepOut {
    pub per_contour: Vec<Vec<ContourKeepOut>>,
    pub merged: Vec<Option<Region>>,
}

fn clean_polyline(pts: &[Point2]) -> Vec<Point2> {
    let mut out: Vec<Point2> = Vec::with_capacity(pts.len());
    for &p in pts {
        if out.last().is_none_or(|q| dist(*q, p) > 1e-6) {
            out.push(p);
        }
    }
    out
}

fn clean_ring(pts: &[Point2]) -> Vec<Point2> {
    let mut out = clean_polyline(pts);
    if out.len() > 1 && out.first().is_some_and(|a| out.last().is_some_and(|b| dist(*a, *b) <= 1e-6)) {
        out.pop();
    }
    out
}

fn point_to_ring_dist(p: Point2, ring: &[Point2]) -> f64 {
    let n = ring.len();
    let mut best = f64::INFINITY;
    for i in 0..n {
        best = best.min(point_segment_distance(p, ring[i], ring[(i + 1) % n]));
    }
    best
}

fn same_wall(a: &[Point2], b: &[Point2]) -> bool {
    if a.len() < 3 || b.len() < 3 {
        return false;
    }
    let eps = 1e-3;
    a.iter().all(|&p| point_to_ring_dist(p, b) <= eps) && b.iter().all(|&p| point_to_ring_dist(p, a) <= eps)
}

fn build_obstacle_region(u: &KeepClearContour, c: &Contour, clear_r: f64) -> Result<Option<Region>, GenError> {
    if clear_r <= 0.0 {
        return Ok(None);
    }
    if !u.closed {
        let open = clean_polyline(&u.pts);
        if open.len() < 2 {
            return Ok(None);
        }
        let swept = Region::sweep(&[open], clear_r)?;
        return Ok((!swept.is_empty()).then_some(swept));
    }
    let ring = clean_ring(&u.pts);
    if ring.len() < 3 {
        return Ok(None);
    }
    if c.role != ContourRole::Open && same_wall(&ring, &c.pts) {
        return Ok(None);
    }
    let u_loop = Loop::new(ring.clone())?;
    let u_area = u_loop.area();
    let u_reg = Region::new(vec![u_loop])?;
    let encloses = !c.pts.is_empty()
        && (c.role == ContourRole::Open || u_area > c.area)
        && c.pts.iter().all(|&p| u_reg.contains(p));
    let reg = if encloses {
        let mut walk = ring;
        if let Some(&first) = walk.first() {
            walk.push(first);
        }
        Region::sweep(&[walk], clear_r)?
    } else {
        u_reg.offset(clear_r)?
    };
    Ok((!reg.is_empty()).then_some(reg))
}

/// Union `a` (if present) with `b`.
pub(super) fn union_regions(a: Option<&Region>, b: &Region) -> Result<Region, GenError> {
    Ok(match a {
        Some(base) => base.union(b)?,
        None => b.clone(),
    })
}

/// Build per-contour named unpicked obstacles and merged forbidden regions.
pub(super) fn build(
    cs: &[Contour],
    keep_clear: &[KeepClearContour],
    base: &ForbiddenMap,
    clear_r: f64,
) -> Result<KeepOut, GenError> {
    let mut per_contour = Vec::with_capacity(cs.len());
    let mut merged = Vec::with_capacity(cs.len());
    for (k, c) in cs.iter().enumerate() {
        let mut obs = Vec::new();
        let mut combined = base.of(k).cloned();
        for u in keep_clear {
            if let Some(region) = build_obstacle_region(u, c, clear_r)? {
                combined = Some(union_regions(combined.as_ref(), &region)?);
                obs.push(ContourKeepOut { label: u.label.clone(), region });
            }
        }
        per_contour.push(obs);
        merged.push(combined);
    }
    Ok(KeepOut { per_contour, merged })
}

/// Return the label of the first unpicked contour whose keep-out contains or crosses `pts`.
pub(super) fn blocker_for_points<'a>(obs: &'a [ContourKeepOut], pts: &[Point2]) -> Option<&'a str> {
    obs.iter().find(|o| !clear(Some(&o.region), pts)).map(|o| o.label.as_str())
}

/// Refusal text when a small hole's centre pierces into an obstacle or outside its cut.
pub(super) fn small_center_err(
    label: &str,
    inside_cut: bool,
    base: Option<&Region>,
    obs: &[ContourKeepOut],
    cpt: Point2,
) -> GenError {
    let note = if inside_cut && clear(base, &[cpt]) {
        blocker_for_points(obs, &[cpt]).map_or_else(String::new, |w| format!(" (obstructed by {w})"))
    } else {
        String::new()
    };
    Voice::PLASMA.invalid(format!(
        "{label} is a small hole whose centre stands outside its own cut{note} - the perpendicular lead-in from the centre has no room"
    ))
}

/// Refusal text when a small hole's straight lead from the centre hits an obstacle.
pub(super) fn small_lead_err(
    at: &str,
    label: &str,
    inside_cut: bool,
    base: Option<&Region>,
    obs: &[ContourKeepOut],
    line: &[Point2],
) -> GenError {
    let target = (inside_cut && clear(base, line))
        .then(|| blocker_for_points(obs, line))
        .flatten()
        .unwrap_or("the part");
    Voice::PLASMA.invalid(format!(
        "{at}: the straight lead-in from the centre of {label} (a small hole) would cross {target} - pick another point on the hole, or clear the start point"
    ))
}

/// Return the label of the unpicked contour that blocks `ask` when `base` had room.
pub(super) fn blocker_for_lead<'a>(
    obs: &'a [ContourKeepOut],
    base: Option<&Region>,
    ask: LeadAsk,
    tries: u32,
) -> Option<&'a str> {
    if obs.is_empty() {
        return None;
    }
    let mut scratch = Vec::new();
    lead(ask, base, tries, &mut scratch, ("plasma", ""))?;
    for o in obs {
        if let Ok(u) = union_regions(base, &o.region)
            && lead(ask, Some(&u), tries, &mut scratch, ("plasma", "")).is_none()
        {
            return Some(o.label.as_str());
        }
    }
    None
}

/// Return the label of the unpicked contour that blocks an edge-start lead when `base` had room.
pub(super) fn blocker_for_edge<'a>(
    obs: &'a [ContourKeepOut],
    base: Option<&Region>,
    s: Point2,
    plate: &Region,
    r: f64,
) -> Option<&'a str> {
    if obs.is_empty() {
        return None;
    }
    edge_lead(s, plate, base, r)?;
    for o in obs {
        if let Ok(u) = union_regions(base, &o.region)
            && edge_lead(s, plate, Some(&u), r).is_none()
        {
            return Some(o.label.as_str());
        }
    }
    None
}

/// Check every lit move (both closed and open picked contours) against every named
/// unpicked contour of its drawing, naming the colliding contour on refusal.
pub(super) fn judge(
    path: &Toolpath,
    lit: &[Lit],
    order: &[usize],
    per_contour: &[Vec<ContourKeepOut>],
) -> Result<(), GenError> {
    for sp in lit {
        let Some(&k) = order.get(sp.contour as usize) else { continue };
        let Some(obs) = per_contour.get(k) else { continue };
        if obs.is_empty() {
            continue;
        }
        // `kerf_law` skips `ContourRole::Open` for picked self-intersections; for unpicked
        // drawing contours, judge open cuts identically by checking under `Outer`.
        let check = Lit { role: ContourRole::Outer, ..*sp };
        for o in obs {
            if let Err(err) = kerf_law(path, &[check], &o.region, Voice::PLASMA) {
                let mut msg = err.to_string().replace("into the part ", &format!("into {} ", o.label));
                if sp.role == ContourRole::Open {
                    msg = msg.replacen("contour C", "open run C", 1);
                }
                return Err(Voice::PLASMA.invalid(msg).with_ghost(path));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::path_picks::PathPicks;
    use crate::plasma::{plasma_profile_with_keepout, ContourOverride, PlasmaParams, SMALL_HOLE_DIA, SMALL_HOLE_FEED};

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
        Loop::new(vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)]).unwrap()
    }

    fn params() -> PlasmaParams {
        PlasmaParams {
            kerf: 1.5,
            control_comp: false,
            reversed: false,
            lead_in: 4.0,
            lead_out: 3.0,
            small_hole_dia: SMALL_HOLE_DIA,
            small_hole_feed: SMALL_HOLE_FEED,
            overburn: 0.0,
            thickness: 6.0,
            feed: Some(2500.0),
            clearance_z: 10.0,
            cut_z: 0.0,
            pierce_height: None,
            cut_height: None,
            pierce_delay: None,
            model_excess: 0.0,
            file_tolerance: false,
            rules: Default::default(),
            tabs: None,
            leads: Default::default(),
            finish: Default::default(),
        }
    }

    #[test]
    fn open_cut_crossing_unpicked_open_outline_refuses_and_names_it() {
        let open_cut = vec![Point2::new(10.0, 50.0), Point2::new(90.0, 50.0)];
        let wall = KeepClearContour {
            label: "Open chain 2 (window)".into(),
            pts: vec![Point2::new(50.0, 20.0), Point2::new(50.0, 80.0), Point2::new(80.0, 80.0)],
            closed: false,
        };
        let err = plasma_profile_with_keepout(&[], &[open_cut], &[], &[wall], &Region::empty(), &params(), &PathPicks::default(), None)
            .expect_err("open cut crossing unpicked outline must refuse");
        assert!(err.to_string().contains("Open chain 2 (window)"), "{err}");
    }

    #[test]
    fn small_hole_with_unpicked_centre_island_refuses_and_names_it() {
        let hole = rect(0.0, 0.0, 20.0, 20.0);
        let island = KeepClearContour {
            label: "Closed loop 3 (island)".into(),
            pts: vec![Point2::new(8.0, 8.0), Point2::new(12.0, 8.0), Point2::new(12.0, 12.0), Point2::new(8.0, 12.0)],
            closed: true,
        };
        let ov = [ContourOverride { role: Some(ContourRole::Inner), reverse: false }];
        let err = plasma_profile_with_keepout(&[hole], &[], &ov, &[island], &Region::empty(), &params(), &PathPicks::default(), None)
            .expect_err("small hole centre on unpicked island must refuse");
        let msg = err.to_string();
        assert!(msg.contains("Closed loop 3 (island)") && msg.contains("is a small hole whose centre stands outside its own cut"), "{msg}");
    }

    #[test]
    fn close_unpicked_outline_blocks_cut_and_names_contour() {
        let part = rect(50.5, 40.5, 149.5, 119.5);
        let window = KeepClearContour {
            label: "Open chain 1 (window)".into(),
            pts: vec![
                Point2::new(50.0, 40.0),
                Point2::new(150.0, 40.0),
                Point2::new(150.0, 120.0),
                Point2::new(50.0, 120.0),
                Point2::new(50.0, 40.05),
            ],
            closed: false,
        };
        let ov = [ContourOverride { role: Some(ContourRole::Outer), reverse: false }];
        let mut p = params();
        p.lead_in = 0.0;
        p.lead_out = 0.0;
        let err = plasma_profile_with_keepout(&[part], &[], &ov, &[window], &Region::empty(), &p, &PathPicks::default(), None)
            .expect_err("cut within half-kerf of unpicked window must refuse");
        assert!(err.to_string().contains("Open chain 1 (window)"), "{err}");
    }
}
