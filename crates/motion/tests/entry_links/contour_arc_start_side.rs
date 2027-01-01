//! #8273: a 2D Contour with the Arc entry starts in the middle of a straight side along X or Y, so each level goes down on one G18 or G19
//! arc. On a corner arc of the ring it went down on many short chords. The start stays where no such side has room, and where something else
//! has a say in it: a picked start, tabs, compensation in the control, the level link Keep down, or a way down that is over air now.
//!
//! Provenance: the job of the issue and our own outlines; the depth is measured on our own height grid. No vendor material consulted.
//!
//! Gate map: covers camcraft_motion::machining2d (contour, contour_start_arc, contour_start, contour_comp, lead_fit, contour_entry_arc).

use camcraft_motion::approach::Compensation;
use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::Link;
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour, contour_avoid};
use camcraft_motion::path_picks::{PathPick, PathPicks};
use camcraft_motion::tools::ToolGeom;
use camcraft_motion::verify::{AvoidItem, AvoidSpec, Cutter};

use super::contour_arc_start_stock::dives;
use super::contour_arc_transition_depth::{assert_within_stepdown, contour_params, square};

const LEVELS: usize = 4;

pub(super) const LEADS: [Lead; 2] = [Lead::Arc { radius: 3.0 }, Lead::Linear { length: 5.0 }];

/// The plate of the issue, 100 x 60 with corners R8 of `n` chords.
pub(super) fn plate(n: usize) -> Region {
    let corners = [(42.0, 22.0, 0.0), (-42.0, 22.0, 90.0), (-42.0, -22.0, 180.0), (42.0, -22.0, 270.0)];
    let arc = |(x, y, from): (f64, f64, f64)| (0..=n).map(move |k| { let a = (from + 90.0 * k as f64 / n as f64).to_radians(); Point2::new(x + 8.0 * a.cos(), y + 8.0 * a.sin()) });
    Region::new(vec![Loop::new(corners.into_iter().flat_map(arc).collect()).unwrap()]).unwrap()
}

/// 100 x 60 with a notch of 14 mm from above, down to Y-10.
pub(super) fn notched() -> Region {
    let at = [(7, 30), (7, -10), (-7, -10), (-7, 30), (-50, 30), (-50, -30), (50, -30), (50, 30)].map(|(x, y)| Point2::new(f64::from(x), f64::from(y)));
    Region::new(vec![Loop::new(at.to_vec()).unwrap()]).unwrap()
}

/// `part` turned about the origin.
fn turned(part: &Region, degrees: f64) -> Region {
    let (s, c) = degrees.to_radians().sin_cos();
    let turn = |l: &Loop| Loop::new(l.points().iter().map(|p| Point2::new(c * p.x - s * p.y, s * p.x + c * p.y)).collect()).unwrap();
    Region::new(part.loops().iter().map(turn).collect()).unwrap()
}

/// D6 from Z20 to Z12 in steps of 2, down on the Arc entry.
pub(super) fn job(lead: Lead) -> ContourParams {
    let p = contour_params(Entry3D::Arc, Link::Retract, None);
    ContourParams { lead, clearance_z: 40.0, retract_z: 30.0, top_z: 20.0, bottom_z: 12.0, stepdown: 2.0, ..p }
}

pub(super) fn cut(part: &Region, p: &ContourParams) -> Toolpath {
    let t = contour(part, p).expect("a contour");
    assert!(t.is_chained() && t.all_finite());
    t
}

fn down(t: &Toolpath) -> Vec<&Move> {
    t.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.to.z < m.from.z - 1e-9).collect()
}

/// Where the ring starts: the end of the lead-in is the first point of the ring, and each job here has a lead with one move.
pub(super) fn starts(t: &Toolpath) -> Vec<(f64, f64)> {
    let flat = |m: &Move| m.kind == MoveKind::Feed && m.from.z == m.to.z;
    (1..t.moves.len()).filter(|&i| flat(&t.moves[i]) && !flat(&t.moves[i - 1])).map(|i| (t.moves[i].to.x, t.moves[i].to.y)).collect()
}

/// The job with a plunge, which does not move the start.
pub(super) fn plunged(part: &Region, p: &ContourParams) -> Toolpath {
    let mut p = p.clone();
    p.links.approach.center_cutting = true;
    (p.entry, p.links.transition) = (Entry3D::Plunge, None);
    cut(part, &p)
}

/// The start without the rule.
pub(super) fn old_starts(part: &Region, p: &ContourParams) -> Vec<(f64, f64)> {
    starts(&plunged(part, p))
}

/// Where the first ring starts: the tool comes back to it. A link of a plunge in a bore and an extension can come before the lead-in, so the third
/// move is read first.
pub(super) fn ring_start(t: &Toolpath) -> (f64, f64) {
    let flat: Vec<_> = t.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.from.z == m.to.z).collect();
    let ends: Vec<_> = flat.iter().take_while(|m| m.to.z == flat[0].to.z).map(|m| (m.to.x, m.to.y)).collect();
    let again = |i: usize| ends[i + 1..].iter().any(|q| (q.0 - ends[i].0).hypot(q.1 - ends[i].1) < 1e-6);
    ends[(0..3).rev().find(|&i| again(i)).expect("a closed ring")]
}

/// The job with its start picked where it was without the rule.
pub(super) fn from_the_old_start(part: &Region, p: &ContourParams) -> ContourParams {
    let (x, y) = ring_start(&plunged(part, p));
    ContourParams { picks: PathPicks { start: vec![PathPick::xy(Point2::new(x, y))], ..Default::default() }, ..p.clone() }
}

fn assert_no_dive_into_material(what: &str, t: &Toolpath, p: &ContourParams) {
    let dives = dives(t, p);
    assert!(dives.is_empty(), "{what}: a straight way down goes through {dives:.3?} mm: {:?}", t.notes);
}

fn is_chords(t: &Toolpath) -> bool {
    t.notes.iter().any(|n| n.contains("oblique vertical arc posted as chords"))
}

#[test]
fn each_level_of_the_reported_plate_goes_down_on_one_arc() {
    for lead in LEADS {
        for climb in [true, false] {
            for n in [8, 24] {
                let what = format!("{lead:?}, climb {climb}, {n} chords");
                let p = ContourParams { climb, ..job(lead) };
                let t = cut(&plate(n), &p);
                let down = down(&t);
                assert!(down.len() == LEVELS && down.iter().all(|m| m.arc.is_some_and(|a| !a.plane.is_xy())), "{what}: {down:?}");
                assert!(!is_chords(&t), "{what}: {:?}", t.notes);
                // In the middle of the long side, on the side where the ring runs first.
                assert_eq!(starts(&t), vec![(0.0, if climb { -33.0 } else { 33.0 }); LEVELS], "{what}");
                let short = t.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.arc.is_none() && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) < 0.2).count();
                assert_eq!(short, 0, "{what}: no move of a part of a millimetre after the lead");
                assert_within_stepdown(&what, &t, &p);
            }
        }
    }
}

#[test]
fn a_part_with_no_side_along_an_axis_keeps_its_start() {
    for lead in LEADS {
        for part in [turned(&plate(24), 20.0), turned(&square(0.0, 0.0, 60.0, 60.0), 45.0)] {
            let t = cut(&part, &job(lead));
            assert!(is_chords(&t), "{lead:?}: {:?}", t.notes);
            assert_eq!(starts(&t), old_starts(&part, &job(lead)), "{lead:?}");
        }
    }
}

/// A second plate stands beyond the long side at Y-30. At 8 mm the lead has no room there. At 11 mm the lead has it, and the arc over the lead,
/// which goes 4.5 mm farther out, has not. The start goes on a side that has room for the two.
#[test]
fn a_side_with_no_room_for_the_lead_is_not_taken() {
    let two = |gap: f64| Region::new([plate(24).loops(), square(-50.0, -90.0, 50.0, -30.0 - gap).loops()].concat()).unwrap();
    let p = job(Lead::Arc { radius: 3.0 });
    // At 14 mm the arc has 5 mm: more than its length in the plane, and less than its radius of 6 mm.
    for gap in [14.0, 40.0] {
        let far = starts(&cut(&two(gap), &p));
        assert!(far.contains(&(0.0, -33.0)), "with room at {gap} mm: {far:?}");
    }
    for gap in [8.0, 11.0] {
        let near = cut(&two(gap), &p);
        assert!(!starts(&near).iter().any(|s| s.1 == -33.0), "{gap} mm: {:?}", starts(&near));
        assert!(!is_chords(&near) && down(&near).iter().all(|m| m.arc.is_some()), "{gap} mm, each plate has another side: {:?}", near.notes);
    }
    // At 17 mm the lead-in and the arc have room, and a lead-out of 16 mm has not.
    let mut long_out = p.clone();
    long_out.links.approach.lead_out = Some(Lead::Arc { radius: 16.0 });
    assert!(starts(&cut(&two(17.0), &p)).contains(&(0.0, -33.0)), "a lead-out of 3 mm");
    let near = starts(&cut(&two(17.0), &long_out));
    assert!(!near.iter().any(|s| s.1 == -33.0), "a lead-out of 16 mm: {near:?}");
    // The arc is over the extension of the lead-in, so with 4 mm of it the arc has no room there.
    let mut extended = p.clone();
    extended.links.approach.ext_in = 4.0;
    let near = starts(&cut(&two(17.0), &extended));
    assert!(!near.iter().any(|s| s.1 == -33.0), "an extension of 4 mm: {near:?}");
}

/// 95 mm deep, each level of a bore goes down on one arc of the same radius. A start that has such an arc already stays, also where the bore has no
/// room for one arc over the whole depth: 13 mm are free over the lower side of the notched part.
#[test]
fn a_deep_bore_goes_down_on_one_arc_on_each_level() {
    for (part, want) in [(plate(24), None), (notched(), Some((0.0, -27.0)))] {
        let p = ContourParams { side: Side::Inside, climb: false, bottom_z: -75.0, stepdown: 5.0, ..job(LEADS[0]) };
        let (t, old) = (cut(&part, &p), ring_start(&plunged(&part, &p)));
        assert_eq!(starts(&t).len(), 19);
        assert!(!is_chords(&t) && down(&t).iter().all(|m| m.kind == MoveKind::Plunge || m.arc.is_some_and(|a| !a.plane.is_xy())), "{:?}", t.notes);
        // The notched one starts in the middle of a side already, for the room of its lead, and says so.
        assert_eq!(t.notes.iter().any(|n| n.contains("the ring starts mid-run")), want.is_some(), "{:?}", t.notes);
        assert!(want.map_or(ring_start(&t) != old, |w| ring_start(&t) == w && old == w), "{:?}, {old:?}", ring_start(&t));
        assert_within_stepdown("a deep bore", &t, &p);
    }
}

/// An arc between two levels counts too, where the first level has another entry. In a bore no level opened the column for it, and it is one arc.
#[test]
fn a_transition_on_an_arc_goes_down_on_one_arc() {
    for (side, climb, want) in [(Side::Outside, true, (0.0, -33.0)), (Side::Inside, false, (0.0, 27.0))] {
        for entry in [Entry3D::Ramp, Entry3D::Helix, Entry3D::Plunge] {
            let mut p = ContourParams { side, climb, entry, bottom_z: 0.0, stepdown: 4.0, ..job(LEADS[0]) };
            (p.links.transition, p.links.approach.plunge_height) = (Some(Entry3D::Arc), 1.0);
            let t = cut(&plate(24), &p);
            let what = format!("{side:?}, {entry:?}: {:?}", t.notes);
            assert_eq!(starts(&t).last(), Some(&want), "{what}");
            assert!(down_arcs(&t) >= 4 && !is_chords(&t), "{} arcs down, {what}", down_arcs(&t));
            assert!(side == Side::Outside || !t.notes.iter().any(|n| n.contains("Arc entry is not taken")), "{what}");
            assert_within_stepdown(&what, &t, &p);
        }
    }
}

/// The wall of a pocket of the same size. In climb milling the old start goes along the lower side already, so it stays.
#[test]
fn each_level_of_a_bore_goes_down_on_one_arc() {
    for climb in [true, false] {
        let p = ContourParams { side: Side::Inside, climb, ..job(LEADS[0]) };
        let t = cut(&plate(24), &p);
        let old = old_starts(&plate(24), &p);
        assert!(old.iter().all(|s| s.0.abs() > 41.0), "climb {climb}: beside a corner arc: {old:?}");
        assert!(if climb { starts(&t) == old } else { starts(&t).iter().all(|s| s.0 == 0.0 && s.1.abs() == 27.0) }, "climb {climb}: {:?}", starts(&t));
        assert!(!is_chords(&t) && down(&t).iter().all(|m| m.arc.is_some_and(|a| !a.plane.is_xy())), "climb {climb}: {:?}", t.notes);
        assert_within_stepdown(&format!("a bore, climb {climb}"), &t, &p);
    }
}

/// No side of the bore has room for a lead of 40 mm, so nothing moves.
#[test]
fn a_bore_with_no_room_for_the_whole_lead_keeps_its_start() {
    let bore = square(0.0, 0.0, 60.0, 60.0);
    let p = ContourParams { side: Side::Inside, ..job(Lead::Arc { radius: 40.0 }) };
    assert_eq!(starts(&cut(&bore, &p)), old_starts(&bore, &p));
}

#[test]
fn a_pick_keep_down_compensation_and_another_entry_keep_their_start() {
    let part = plate(24);
    for lead in LEADS {
        let mut picked = job(lead);
        picked.picks = PathPicks { start: vec![PathPick::xy(Point2::new(53.0, 5.0))], ..Default::default() };
        assert!(starts(&cut(&part, &picked)).iter().all(|s| *s == (53.0, 5.0)), "{lead:?}, picked");
        let mut keep = job(lead);
        keep.links.level = Link::KeepDown;
        assert_eq!(starts(&cut(&part, &keep))[0], old_starts(&part, &keep)[0], "{lead:?}, keep down");
        // The control asks for a start of its own (`seam_mid_run`).
        for compensation in [Compensation::Control, Compensation::Wear] {
            let mut in_control = job(Lead::Perpendicular { length: 5.0 });
            in_control.links.approach.compensation = compensation;
            assert_eq!(starts(&cut(&part, &in_control)), old_starts(&part, &in_control), "compensation {compensation:?}");
        }
        for entry in [Entry3D::Ramp, Entry3D::Helix] {
            let p = ContourParams { entry, ..job(lead) };
            assert_eq!(starts(&cut(&part, &p)), old_starts(&part, &p), "{lead:?}, {entry:?}");
        }
    }
}

/// With tabs each level starts where it did: also in a plate with a hole through it, where two rings share the levels.
#[test]
fn a_job_with_tabs_keeps_the_start_of_each_level() {
    let hole = Region::new([plate(24).loops(), square(-15.0, -10.0, 15.0, 10.0).loops()].concat()).unwrap();
    for lead in LEADS {
        for part in [plate(24), hole.clone()] {
            let p = ContourParams { tab_count: 4, tab_width: 4.0, tab_height: 1.5, ..job(lead) };
            let t = cut(&part, &p);
            assert_eq!(starts(&t), old_starts(&part, &p), "{lead:?}");
            assert_within_stepdown(&format!("tabs, {lead:?}"), &t, &p);
        }
    }
}

/// Outside with no lead-in the arc is not taken, so the start has no reason to move.
#[test]
fn with_no_lead_in_the_start_stays() {
    let p = job(Lead::None);
    let t = cut(&plate(24), &p);
    assert!(t.notes.iter().any(|n| n.contains("the arc stands down with no lead-in")), "{:?}", t.notes);
    let first = |t: &Toolpath| t.moves.iter().find(|m| m.kind != MoveKind::Rapid).map(|m| (m.from.x, m.from.y));
    assert_eq!(first(&t), first(&cut(&plate(24), &ContourParams { entry: Entry3D::Plunge, ..p })));
}

/// Inside with no lead-in the arc goes down along the first cut. In climb milling the old start goes along the lower side already, but the arc
/// to it comes out of the corner, where it has no room: each level was a straight plunge. So the start moves there too.
#[test]
fn a_bore_with_no_lead_goes_down_on_one_arc_along_the_wall() {
    for climb in [true, false] {
        let p = ContourParams { side: Side::Inside, climb, ..job(Lead::None) };
        let t = cut(&plate(24), &p);
        let down = down(&t);
        assert!(down.len() == LEVELS && down.iter().all(|m| m.arc.is_some_and(|a| !a.plane.is_xy())), "climb {climb}: {down:?}");
        assert!(!is_chords(&t), "climb {climb}: {:?}", t.notes);
        // The arc is over the wall itself, so the ring starts at its end.
        assert!(down.iter().all(|m| m.to.y.abs() == 27.0 && m.from.y == m.to.y), "climb {climb}: {down:?}");
        let what = format!("a bore with no lead, climb {climb}");
        assert_within_stepdown(&what, &t, &p);
        assert_no_dive_into_material(&what, &t, &p);
        // A clamp stands beside the bore, 6 mm from it.
        let t = contour_avoid(&plate(24), &p, &clamp()).expect("a bore beside a clamp");
        assert!(down_arcs(&t) == LEVELS && !is_chords(&t), "{what}, beside a clamp: {:?}", t.notes);
        assert_no_dive_into_material(&what, &t, &p);
    }
}

fn down_arcs(t: &Toolpath) -> usize {
    down(t).iter().filter(|m| m.arc.is_some_and(|a| !a.plane.is_xy())).count()
}

fn clamp() -> AvoidSpec {
    let v = |i: usize| Point3::new([-10.0, 10.0][i & 1], [-60.0, -36.0][(i >> 1) & 1], [0.0, 24.0][(i >> 2) & 1]);
    let quad = |[a, b, c, d]: [usize; 4]| [Triangle::new(v(a), v(b), v(c)), Triangle::new(v(a), v(c), v(d))];
    let tris = [[4, 5, 7, 6], [0, 2, 3, 1], [0, 1, 5, 4], [2, 6, 7, 3], [1, 3, 7, 5], [2, 0, 4, 6]].into_iter().flat_map(quad).collect();
    let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 25.0, shank_radius: 3.0, shank_len: 20.0, holder_radius: 10.0, holder_len: 20.0 };
    AvoidSpec { items: vec![AvoidItem { label: "clamp".into(), tris, edges: vec![] }], cutter: Cutter::flat(&tool), clearance: 1.0 }
}
