//! #8273: a 2D Contour with the Arc entry starts in the middle of a straight side along X or Y, so each level goes down on one G18 or G19
//! arc. On a corner arc of the ring it went down on many short chords. The start stays where no such side has room, and where something else
//! has a say in it: a picked start, tabs, compensation in the control, the level link Keep down, or a way down that is over air now.
//!
//! Provenance: the job of the issue and our own outlines; the depth is measured on our own height grid. No vendor material consulted.
//!
//! Gate map: covers camcraft_motion::machining2d (contour, contour_start_arc, contour_start, contour_comp, lead_fit, contour_entry_arc).

use camcraft_motion::approach::{CENTER_CUT_REFUSAL, Compensation};
use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::Link;
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour};
use camcraft_motion::path_picks::{PathPick, PathPicks};

use super::contour_arc_transition_depth::{assert_within_stepdown, contour_params, square};

const LEVELS: usize = 4;
const LEADS: [Lead; 2] = [Lead::Arc { radius: 3.0 }, Lead::Linear { length: 5.0 }];

/// The plate of the issue, 100 x 60 with corners R8 of `n` chords.
fn plate(n: usize) -> Region {
    let corners = [(42.0, 22.0, 0.0), (-42.0, 22.0, 90.0), (-42.0, -22.0, 180.0), (42.0, -22.0, 270.0)];
    let arc = |(x, y, from): (f64, f64, f64)| (0..=n).map(move |k| { let a = (from + 90.0 * k as f64 / n as f64).to_radians(); Point2::new(x + 8.0 * a.cos(), y + 8.0 * a.sin()) });
    Region::new(vec![Loop::new(corners.into_iter().flat_map(arc).collect()).unwrap()]).unwrap()
}

/// `part` turned about the origin.
fn turned(part: &Region, degrees: f64) -> Region {
    let (s, c) = degrees.to_radians().sin_cos();
    let turn = |l: &Loop| Loop::new(l.points().iter().map(|p| Point2::new(c * p.x - s * p.y, s * p.x + c * p.y)).collect()).unwrap();
    Region::new(part.loops().iter().map(turn).collect()).unwrap()
}

/// D6 from Z20 to Z12 in steps of 2, down on the Arc entry.
fn job(lead: Lead) -> ContourParams {
    let p = contour_params(Entry3D::Arc, Link::Retract, None);
    ContourParams { lead, clearance_z: 40.0, retract_z: 30.0, top_z: 20.0, bottom_z: 12.0, stepdown: 2.0, ..p }
}

fn cut(part: &Region, p: &ContourParams) -> Toolpath {
    let t = contour(part, p).expect("a contour");
    assert!(t.is_chained() && t.all_finite());
    t
}

fn down(t: &Toolpath) -> Vec<&Move> {
    t.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.to.z < m.from.z - 1e-9).collect()
}

/// Where the ring starts: the end of the lead-in is the first point of the ring, and each job here has a lead with one move.
fn starts(t: &Toolpath) -> Vec<(f64, f64)> {
    let flat = |m: &Move| m.kind == MoveKind::Feed && m.from.z == m.to.z;
    (1..t.moves.len()).filter(|&i| flat(&t.moves[i]) && !flat(&t.moves[i - 1])).map(|i| (t.moves[i].to.x, t.moves[i].to.y)).collect()
}

/// The start without the rule: a plunge does not move it.
fn old_starts(part: &Region, p: &ContourParams) -> Vec<(f64, f64)> {
    let mut p = p.clone();
    p.links.approach.center_cutting = true;
    (p.entry, p.links.transition) = (Entry3D::Plunge, None);
    starts(&cut(part, &p))
}

/// The job with its start picked where it was without the rule.
pub(super) fn from_the_old_start(part: &Region, p: &ContourParams) -> ContourParams {
    let (x, y) = old_starts(part, p)[0];
    ContourParams { picks: PathPicks { start: vec![PathPick::xy(Point2::new(x, y))], ..Default::default() }, ..p.clone() }
}

/// How much material stands under the tool on its deepest straight way down, mm. Read on a grid of 0.5 mm, from a block up to `top`.
fn deepest_dive(t: &Toolpath, top: f64, tool: f64) -> f64 {
    let mut deepest = 0.0_f64;
    const CELL: f64 = 0.5;
    let mut left: std::collections::HashMap<(i64, i64), f64> = std::collections::HashMap::new();
    for m in &t.moves {
        let straight = m.kind != MoveKind::Rapid && m.from.x == m.to.x && m.from.y == m.to.y && m.to.z < m.from.z;
        for (a, b) in m.segments3(0.01) {
            let steps = ((b.x - a.x).hypot(b.y - a.y) / (0.5 * CELL)).ceil().max(1.0) as usize;
            for k in 0..=steps {
                let f = k as f64 / steps as f64;
                let (x, y, z) = (a.x + (b.x - a.x) * f, a.y + (b.y - a.y) * f, a.z + (b.z - a.z) * f);
                // 0.1 mm less than the radius: a column on the edge of the cut is not one of the dive.
                let r = 0.5 * tool - if straight { 0.1 } else { 0.0 };
                let cells = |c: f64| ((c - r) / CELL).ceil() as i64..=((c + r) / CELL).floor() as i64;
                for (ix, iy) in cells(x).flat_map(|ix| cells(y).map(move |iy| (ix, iy))) {
                    if (ix as f64 * CELL - x).hypot(iy as f64 * CELL - y) <= r {
                        let h = left.entry((ix, iy)).or_insert(top);
                        if straight {
                            deepest = deepest.max(*h - z);
                        }
                        *h = h.min(z);
                    }
                }
            }
        }
    }
    deepest
}

pub(super) fn assert_no_dive_into_material(what: &str, t: &Toolpath, top: f64, tool: f64) {
    let dive = deepest_dive(t, top, tool);
    assert!(dive <= 1e-6, "{what}: a straight way down goes through {dive:.3} mm: {:?}", t.notes);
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

/// The drop to the next level is over the end of the cut above, so a tool that does not cut at its centre can take it.
#[test]
fn an_arc_down_to_the_next_level_cuts_one_stepdown_with_a_tool_that_may_not_plunge() {
    let part = square(0.0, 0.0, 60.0, 60.0);
    let mut posted = Vec::new();
    for entry in [Entry3D::Ramp, Entry3D::Helix] {
        for level in [Link::Clearance, Link::Retract] {
            for lead in LEADS {
                let mut p = ContourParams { lead, ..contour_params(entry, level, Some(Entry3D::Arc)) };
                p.links.approach.center_cutting = false;
                let what = format!("{entry:?}, {level:?}, {lead:?}");
                match contour(&part, &p) {
                    Ok(t) => {
                        assert_within_stepdown(&what, &t, &p);
                        assert_no_dive_into_material(&what, &t, p.top_z, p.tool_diameter);
                        posted.push(what);
                    }
                    Err(e) => assert!(e.to_string().contains(CENTER_CUT_REFUSAL), "{what}: {e}"),
                }
            }
        }
    }
    // With an arc lead the way down is across the ring, beside the cut above, so those stay refused.
    assert_eq!(posted.len(), 4, "{posted:#?}");
}

/// The reading above finds a dive: from the old start, a tool that may plunge goes down through more than 3 mm of the stepdown of 4.
#[test]
fn from_the_old_start_the_same_job_dives_into_material() {
    let part = square(0.0, 0.0, 60.0, 60.0);
    let p = from_the_old_start(&part, &contour_params(Entry3D::Ramp, Link::Clearance, Some(Entry3D::Arc)));
    let dive = deepest_dive(&cut(&part, &p), p.top_z, p.tool_diameter);
    assert!(dive > 3.0, "{dive}");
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
/// which goes 6 mm farther out, has not. The start goes on a side that has room for the two.
#[test]
fn a_side_with_no_room_for_the_lead_is_not_taken() {
    let two = |gap: f64| Region::new([plate(24).loops(), square(-50.0, -90.0, 50.0, -30.0 - gap).loops()].concat()).unwrap();
    let p = job(Lead::Arc { radius: 3.0 });
    let far = starts(&cut(&two(40.0), &p));
    assert!(far.contains(&(0.0, -33.0)), "with room: {far:?}");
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

/// The way down at the old start, beside the lower right corner, is over air. A sheet that ends at X30 leaves the right side over air too, so
/// the start goes there and not to the longer lower side. A stock with an arm at the middle of each side leaves none, so the start stays.
#[test]
fn a_way_down_over_air_does_not_go_over_stock() {
    let part = plate(24);
    let on = |stock: Region| ContourParams { stock_footprint: Some(stock), ..job(LEADS[0]) };
    let arms = [(-20, -60), (20, -60), (20, -15), (80, -15), (80, 15), (20, 15), (20, 60), (-20, 60), (-20, 15), (-80, 15), (-80, -15), (-20, -15)];
    let arms = Region::new(vec![Loop::new(arms.map(|(x, y)| Point2::new(f64::from(x), f64::from(y))).to_vec()).unwrap()]).unwrap();
    let old = old_starts(&part, &on(arms.clone()))[0];
    assert!(old.0 > 42.0 && old.1 < -32.9, "beside the lower right corner: {old:?}");
    for (stock, want) in [(square(-70.0, -60.0, 120.0, 60.0), (0.0, -33.0)), (square(-70.0, -60.0, 30.0, 60.0), (53.0, 0.0)), (arms, old)] {
        let mut p = on(stock);
        assert_eq!(starts(&cut(&part, &p))[0], want);
        // A tool that may not plunge has its job over air, and keeps it.
        p.links.approach.center_cutting = false;
        assert_eq!(contour(&part, &p).is_ok(), want.1 != -33.0, "{want:?}");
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
        assert_no_dive_into_material(&what, &t, p.top_z, p.tool_diameter);
    }
}
