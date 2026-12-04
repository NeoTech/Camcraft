//! #4300: the entry in its level. A lead crosses no cut made or planned,
//! no stay-down link and no lead of its level; the swath of the cuts made
//! at the depth of the level is a cleared column; a planner that does not
//! read the level is held to the law by a named refusal. #4629: the exit
//! lead-out and each stretch of a descent at the depth of the level cross
//! no move of the level either; a helix above the level is not held to it.

use super::common::curve;
use super::entry_stage::{band, edge_ring, p, pocket, pocket_ring, ring, stage};
use camcraft_geometry::geo2d::segments_cross;
use super::standins::square_area;
use camcraft_pathkernel::entry::{
    Area, DESCENT_CROSSES, Entry, EntryChoice, EntryKind, EntryPlanner, Exit, LEAD_CROSSES, LEAD_OUT_CROSSES, Proof, lead_path,
};
use camcraft_pathkernel::guide::Family;
use camcraft_pathkernel::link::Level;
use camcraft_pathkernel::plan::Cut;
use camcraft_pathkernel::{KernelRegion, PlanePoint, Point2, Positive, Refusal, Region, Stage, Verdict};

fn choice(k: EntryKind) -> EntryChoice {
    EntryChoice::new(k, 1.0, vec![]).unwrap()
}

fn open(xy: &[(f64, f64)]) -> Cut {
    Cut::new(curve(xy, false, 0, Family::Row), None).unwrap()
}

fn done(v: Verdict<Entry>) -> (Entry, Vec<String>) {
    match v {
        Verdict::Done { out, notes, .. } => (out, notes.iter().map(|n| n.text().to_owned()).collect()),
        other => panic!("the entry stage gives only done verdicts: {other:?}"),
    }
}

/// True when a segment of `a` crosses a segment of `b` properly.
fn cross(a: &[Point2], b: &[Point2]) -> bool {
    a.windows(2).any(|s| b.windows(2).any(|t| segments_cross(s[0], s[1], t[0], t[1])))
}

/// A short stroke across the middle of the lead of `e`, normal to it.
fn across(e: &Entry) -> Vec<Point2> {
    across_path(&lead_path(e).unwrap())
}

/// A short stroke across the middle of `lead`, normal to it.
fn across_path(lead: &[Point2]) -> Vec<Point2> {
    let mid = lead.len() / 2;
    let (a, b) = (lead[mid.saturating_sub(1)], lead[mid]);
    let (m, d) = (p(0.5 * (a.x + b.x), 0.5 * (a.y + b.y)), p(b.x - a.x, b.y - a.y));
    let len = d.x.hypot(d.y);
    let n = p(-d.y / len, d.x / len);
    vec![p(m.x - 2.0 * n.x, m.y - 2.0 * n.y), p(m.x + 2.0 * n.x, m.y + 2.0 * n.y)]
}

#[test]
fn an_arc_lead_never_crosses_a_cut_made_before_it() {
    let r = band(Region::empty());
    let to = edge_ring();
    let planned = [to.clone()];
    let free = done(stage().entry(&to, &r, &Region::empty(), &choice(EntryKind::ArcLead)).unwrap()).0;
    let stroke = across(&free);
    assert!(cross(&lead_path(&free).unwrap(), &stroke), "the stroke crosses the free lead");
    let made = [open(&[(stroke[0].x, stroke[0].y), (stroke[1].x, stroke[1].y)])];
    let level = Level::new(&made, &planned);
    let (e, notes) = done(stage().entry_in_level(&to, &r, &Region::empty(), &choice(EntryKind::ArcLead), level).unwrap());
    let lead = lead_path(&e).unwrap_or_default();
    assert!(!cross(&lead, &stroke), "the lead crosses the cut made before it: {lead:?}");
    assert!(notes.iter().any(|n| n.contains(LEAD_CROSSES)), "the refused try is named: {notes:?}");
}

#[test]
fn an_arc_lead_never_crosses_a_link_or_a_lead_before_it() {
    let r = band(Region::empty());
    let to = edge_ring();
    let planned = [to.clone()];
    let free = done(stage().entry(&to, &r, &Region::empty(), &choice(EntryKind::ArcLead)).unwrap()).0;
    let links = [across(&free)];
    let level = Level::new(&[], &planned).with_links(&links);
    let (e, _) = done(stage().entry_in_level(&to, &r, &Region::empty(), &choice(EntryKind::ArcLead), level).unwrap());
    assert!(!cross(&lead_path(&e).unwrap_or_default(), &links[0]), "the lead crosses the link before it");
}

#[test]
fn the_swath_of_the_cuts_made_in_the_level_is_a_cleared_column() {
    // A closed pocket with no air: with no cleared area an asked arc lead
    // has no entry. The ring at 10 mm is made; the next ring at 14 mm starts
    // inside its swath of radius 3.
    let r = pocket(40.0, 40.0, false);
    let next = ring(&[(14.0, 14.0), (26.0, 14.0), (26.0, 26.0), (14.0, 26.0)]);
    let (made, planned) = ([pocket_ring()], [next.clone()]);
    let asked = choice(EntryKind::ArcLead);
    assert!(stage().entry(&next, &r, &Region::empty(), &asked).is_err(), "no entry without the level");
    let level = Level::new(&made, &planned);
    let (e, _) = done(stage().entry_in_level(&next, &r, &Region::empty(), &asked, level).unwrap());
    assert_eq!(e.kind(), EntryKind::ClearedColumn);
    let Proof::InColumn(_) = e.proof() else { panic!("a column proof") };
    let ring_path: Vec<Point2> = [(10.0, 10.0), (30.0, 10.0), (30.0, 30.0), (10.0, 30.0), (10.0, 10.0)].iter().map(|&(x, y)| p(x, y)).collect();
    let at = e.descent().last().unwrap().at();
    let off = ring_path.windows(2).map(|w| camcraft_geometry::geo2d::point_segment_distance(at, w[0], w[1])).fold(f64::INFINITY, f64::min);
    assert!(off <= 0.01, "the disc comes down in the swath of the made ring: {at:?} is {off} off it");
    assert!(!cross(&lead_path(&e).unwrap_or_default(), &ring_path), "the lead crosses the made ring");
}

/// An entry planner that does not read the level: the stage's own entry.
struct Blind;

impl EntryPlanner for Blind {
    fn entry(&self, first: &Cut, r: &KernelRegion, cleared: &Region, e: &EntryChoice) -> Result<Verdict<Entry>, Refusal> {
        stage().entry(first, r, cleared, e)
    }
    fn exit(&self, last: &Cut, r: &KernelRegion, cleared: &Region) -> Result<Exit, Refusal> {
        stage().exit(last, r, cleared)
    }
}

#[test]
fn a_planner_that_does_not_read_the_level_is_refused_by_name_where_its_lead_crosses() {
    let r = band(Region::empty());
    let to = edge_ring();
    let planned = [to.clone()];
    let free = done(Blind.entry(&to, &r, &Region::empty(), &choice(EntryKind::ArcLead)).unwrap()).0;
    let links = [across(&free)];
    let crossing = Level::new(&[], &planned).with_links(&links);
    let refused = Blind.entry_in_level(&to, &r, &Region::empty(), &choice(EntryKind::ArcLead), crossing).unwrap_err();
    assert_eq!(refused.reason(), LEAD_CROSSES);
    let clear = Level::new(&[], &planned);
    assert!(Blind.entry_in_level(&to, &r, &Region::empty(), &choice(EntryKind::ArcLead), clear).is_ok());
}

/// The path in the plane of the lead-out of `x`, empty if it has none.
fn lead_out_path(x: &Exit) -> Vec<Point2> {
    x.lead_out().map(|l| l.iter().map(|q| q.at()).collect()).unwrap_or_default()
}

/// The path in the plane of the descent of `e`, from the end of its
/// approach.
fn descent_xy(e: &Entry) -> Vec<Point2> {
    e.approach().last().into_iter().chain(e.descent()).map(|q| q.at()).collect()
}

/// A stroke from the centre of the helix of `e` out across its circle, on
/// the side away from the cut start.
fn across_helix(e: &Entry) -> Vec<Point2> {
    let ring = descent_xy(e);
    let (lo, hi) = ring.iter().fold((p(f64::MAX, f64::MAX), p(f64::MIN, f64::MIN)), |(l, h), q| (p(l.x.min(q.x), l.y.min(q.y)), p(h.x.max(q.x), h.y.max(q.y))));
    let c = p(0.5 * (lo.x + hi.x), 0.5 * (lo.y + hi.y));
    // Off the centre line, so that the stroke misses the chord ends there.
    let y = c.y + 0.3 * (hi.y - c.y);
    vec![p(c.x + 0.1, y), p(hi.x + 2.0, y)]
}

#[test]
fn a_helix_above_its_level_is_not_refused_for_a_cut_under_it() {
    // The crossing law holds feeds at one depth: the helix turns above the
    // level, so a cut of the level under its circle is no crossing.
    let r = pocket(40.0, 40.0, false);
    let to = pocket_ring();
    let asked = choice(EntryKind::Helix);
    let free = done(stage().entry(&to, &r, &Region::empty(), &asked).unwrap()).0;
    assert_eq!(free.kind(), EntryKind::Helix, "a helix fits without the level");
    let stroke = across_helix(&free);
    assert!(cross(&descent_xy(&free), &stroke), "the stroke runs under the free helix");
    let planned = [to.clone(), open(&[(stroke[0].x, stroke[0].y), (stroke[1].x, stroke[1].y)])];
    let (e, notes) = done(stage().entry_in_level(&to, &r, &Region::empty(), &asked, Level::new(&[], &planned)).unwrap());
    assert_eq!(e, free, "the helix is kept");
    assert!(!notes.iter().any(|n| n.contains(DESCENT_CROSSES)), "no false refusal: {notes:?}");
}

/// An entry planner whose descent ends with a feed at the depth of the
/// level: a ramp from 2 mm above down to the cut start at `(10, 13)`, then
/// along `x = 10` to the start of the cut at `(10, 10)`. It does not read the
/// level.
struct FlatTail(EntryKind);

impl EntryPlanner for FlatTail {
    fn entry(&self, first: &Cut, r: &KernelRegion, _cleared: &Region, e: &EntryChoice) -> Result<Verdict<Entry>, Refusal> {
        let tool = r.planar().map(|q| q.tool()).ok_or_else(|| Refusal::new(Stage::Entry, "planar only"))?;
        let at = first.curve().pts()[0];
        let proof = Proof::IntoMaterial { area: Area::new(square_area(p(0.0, 0.0), 40.0)?)?, angle_or_pitch: Positive::new(Stage::Entry, 5.0)? };
        let d = at.depth();
        let descent = vec![PlanePoint::new(p(13.0, 13.0), d + 1.0)?, PlanePoint::new(p(10.0, 13.0), d)?, at];
        Entry::new(self.0, vec![PlanePoint::new(p(16.0, 13.0), d + 2.0)?], descent, proof, e, tool).map(Verdict::done)
    }
    fn exit(&self, last: &Cut, r: &KernelRegion, cleared: &Region) -> Result<Exit, Refusal> {
        stage().exit(last, r, cleared)
    }
}

#[test]
fn a_descent_never_feeds_across_a_cut_at_the_depth_of_its_level() {
    let r = pocket(40.0, 40.0, false);
    let to = pocket_ring();
    // The stroke crosses the flat tail at (10, 11.5), at the depth of the
    // level.
    let stroke = open(&[(8.0, 11.5), (12.0, 11.5)]);
    let (crossing, clear) = ([to.clone(), stroke], [to.clone()]);
    for kind in [EntryKind::Helix, EntryKind::Ramp] {
        let planner = FlatTail(kind);
        let asked = choice(kind);
        let refused = planner.entry_in_level(&to, &r, &Region::empty(), &asked, Level::new(&[], &crossing)).unwrap_err();
        assert_eq!(refused.reason(), DESCENT_CROSSES, "{kind:?}");
        assert!(planner.entry_in_level(&to, &r, &Region::empty(), &asked, Level::new(&[], &clear)).is_ok(), "{kind:?}");
    }
    let above = open(&[(12.0, 12.0), (12.0, 14.0)]);
    let level = [to.clone(), above];
    assert!(FlatTail(EntryKind::Ramp).entry_in_level(&to, &r, &Region::empty(), &choice(EntryKind::Ramp), Level::new(&[], &level)).is_ok(), "a cut under the slope above the level is no crossing");
}

#[test]
fn a_lead_out_never_crosses_a_move_of_its_level() {
    let r = band(Region::empty());
    let last = edge_ring();
    let free = stage().exit(&last, &r, &Region::empty()).unwrap();
    let stroke = across_path(&lead_out_path(&free));
    assert!(cross(&lead_out_path(&free), &stroke), "the stroke crosses the free lead-out");
    let (made, links) = ([last.clone()], [stroke.clone()]);
    let x = stage().exit_in_level(&last, &r, &Region::empty(), Level::new(&made, &[]).with_links(&links)).unwrap();
    assert!(!cross(&lead_out_path(&x), &stroke), "the lead-out crosses a link of its level");
    if x.lead_out().is_none() {
        assert_eq!(x.fallback().map(|f| f.reason()), Some(LEAD_OUT_CROSSES), "the lift is named");
    }
}

#[test]
fn a_planner_that_does_not_read_the_level_is_held_to_it_for_the_lead_out() {
    let (band_r, last) = (band(Region::empty()), edge_ring());
    let links = [across_path(&lead_out_path(&Blind.exit(&last, &band_r, &Region::empty()).unwrap()))];
    let made = [last.clone()];
    let x = Blind.exit_in_level(&last, &band_r, &Region::empty(), Level::new(&made, &[]).with_links(&links)).unwrap();
    assert!(x.lead_out().is_none(), "the crossing lead-out is dropped");
    assert_eq!(x.fallback().map(|f| f.reason()), Some(LEAD_OUT_CROSSES));
    let clear = Blind.exit_in_level(&last, &band_r, &Region::empty(), Level::new(&made, &[])).unwrap();
    assert!(clear.lead_out().is_some(), "a clear lead-out stays");
}
