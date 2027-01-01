//! #8273: the automatic start of a 2D Contour with the Arc entry, and the stock at its way down. The tool does not go down over stock where it
//! went down over air, and a tool that may not plunge keeps each job that it has.
//!
//! Provenance: our own outlines and stocks; the depth is measured on our own height grid. No vendor material consulted.
//!
//! Gate map: covers camcraft_motion::machining2d (contour, contour_start_arc, contour_start, contour_entry_arc).

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::Link;
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour};

use super::contour_arc_start_side::{LEADS, cut, from_the_old_start, job, notched, old_starts, plate, plunged, ring_start, starts};
use super::contour_arc_transition_depth::{contour_params, square};

/// How much material stands under the tool on each straight way down into it, mm. Read on a grid of 0.5 mm, from the stock of the job up to Top Z.
/// A job with no stated stock has it everywhere.
pub(super) fn dives(t: &Toolpath, p: &ContourParams) -> Vec<f64> {
    let (top, tool, mut all) = (p.top_z, p.tool_diameter, Vec::new());
    let stock = |x: f64, y: f64| if p.stock_footprint.as_ref().is_none_or(|s| s.contains(Point2::new(x, y))) { top } else { f64::NEG_INFINITY };
    const CELL: f64 = 0.5;
    let mut left: std::collections::HashMap<(i64, i64), f64> = std::collections::HashMap::new();
    for m in &t.moves {
        let straight = m.kind != MoveKind::Rapid && m.from.x == m.to.x && m.from.y == m.to.y && m.to.z < m.from.z;
        let mut deepest = 0.0_f64;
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
                        let h = left.entry((ix, iy)).or_insert_with(|| stock(ix as f64 * CELL, iy as f64 * CELL));
                        if straight {
                            deepest = deepest.max(*h - z);
                        }
                        *h = h.min(z);
                    }
                }
            }
        }
        if deepest > 1e-6 {
            all.push(deepest);
        }
    }
    all
}

/// The reading of the height grid finds a dive: from the old start, a tool that may plunge goes down through more than 3 mm of the stepdown of 4.
#[test]
fn the_height_grid_finds_a_dive_into_material() {
    let part = square(0.0, 0.0, 60.0, 60.0);
    let p = from_the_old_start(&part, &contour_params(Entry3D::Ramp, Link::Clearance, Some(Entry3D::Arc)));
    let dives = dives(&cut(&part, &p), &p);
    assert!(dives.iter().any(|d| *d > 3.0), "{dives:?}");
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
    // The sheet ends 5 mm below the part, at the old start only: there the tool drops over air and comes in over the sheet on the arc. So the start
    // stays. With that edge along the whole part the drop is over air on the lower side too.
    let ends = |x: f64| [(-120.0, -60.0), (x, -60.0), (x, -35.0), (120.0, -35.0), (120.0, 120.0), (-120.0, 120.0)].map(|(x, y)| Point2::new(x, y));
    for (x, want) in [(30.0, old), (-60.0, (0.0, -33.0))] {
        let t = cut(&part, &on(Region::new(vec![Loop::new(ends(x).to_vec()).unwrap()]).unwrap()));
        assert_eq!(starts(&t)[0], want, "a margin of 5 mm from X{x}");
        assert!(!t.notes.iter().any(|n| n.contains("dive")), "a margin of 5 mm from X{x}: {:?}", t.notes);
    }
    // A hole of 10 mm in the sheet is round the lead-in at the old start. The first level of a Plunge entry goes down there, over air, so its start
    // stays. The arc drops 4.5 mm farther out, over the sheet at each of the two starts.
    let hole = square(40.0, -41.0, 50.0, -31.0);
    let hole = Loop::new(hole.loops()[0].points().iter().rev().copied().collect()).unwrap();
    let mut p = on(Region::new([square(-120.0, -120.0, 120.0, 120.0).loops(), &[hole]].concat()).unwrap());
    p.links.transition = Some(Entry3D::Arc);
    for (entry, want) in [(Entry3D::Arc, (0.0, -33.0)), (Entry3D::Plunge, old)] {
        assert_eq!(starts(&cut(&part, &ContourParams { entry, ..p.clone() }))[0], want, "{entry:?}, a hole round the lead-in");
    }
    // The arc at the old start is shorter, because the second part has the place of the whole one. It drops past the edge of the sheet. So the start
    // goes on the right side, where the tool goes down past that edge too, and not on the longer lower one.
    let (two, p) = (beside_a_second_part(), on(square(-120.0, -120.0, 51.0, 120.0)));
    assert_eq!(starts(&cut(&two, &p))[0], (53.0, 0.0), "a short arc over air");
    // The tip of a second block is beside the arc to the right side: 2.9 mm from its middle, and more than 3 mm from each of its two ends.
    let tip = Loop::new([(58.2, 5.9), (64.0, 23.0), (54.0, 23.0)].map(|(x, y)| Point2::new(x, y)).to_vec()).unwrap();
    let mut p = on(Region::new([square(-70.0, -60.0, 30.0, 60.0).loops(), &[tip]].concat()).unwrap());
    p.links.approach.center_cutting = false;
    assert_eq!(starts(&cut(&part, &p))[0], old, "a tip beside the arc");
    // With no stock near, such a tool goes to the lower side. In a bore its start stays, over air too.
    for (side, climb) in [(Side::Outside, true), (Side::Inside, false)] {
        let p = ContourParams { side, climb, stock_footprint: Some(square(200.0, 200.0, 210.0, 210.0)), ..p.clone() };
        assert_eq!(ring_start(&cut(&part, &p)) != ring_start(&plunged(&part, &p)), side == Side::Outside, "{side:?}, over air");
    }
}

/// 100 x 60 with sharp corners, and a second part beside the sheet. It has the place of each arc, also of a short one, at the old start near the
/// lower right corner.
fn beside_a_second_part() -> Region {
    Region::new([square(-50.0, -30.0, 50.0, 30.0).loops(), square(52.0, -70.0, 80.0, -42.0).loops()].concat()).unwrap()
}

/// The second part has the place of the arc at the old start, so the tool goes straight down there, in a notch of the sheet: over air. That the
/// arc would come from over stock says nothing. So the start goes on the right side, which is past the sheet, and not on the longer lower
/// one. With no notch it goes there, but not for a tool that may not plunge: that one goes over air only.
#[test]
fn a_straight_way_down_over_air_does_not_go_over_stock() {
    let part = beside_a_second_part();
    for (notch, want) in [(true, (53.0, 0.0)), (false, (0.0, -33.0))] {
        let edge: &[(f64, f64)] = if notch { &[(51.0, -41.5), (47.0, -41.5), (47.0, -34.0), (51.0, -34.0)] } else { &[] };
        let sheet = [(-70.0, -60.0), (51.0, -60.0)].iter().chain(edge).chain(&[(51.0, 60.0), (-70.0, 60.0)]).map(|&(x, y)| Point2::new(x, y)).collect();
        let sheet = Region::new(vec![Loop::new(sheet).unwrap()]).unwrap();
        let mut p = ContourParams { stock_footprint: Some(sheet), ..job(Lead::Perpendicular { length: 5.0 }) };
        assert_eq!(starts(&cut(&part, &p))[0], want, "notch {notch}");
        p.links.approach.center_cutting = false;
        assert_eq!(starts(&cut(&part, &p))[0], (53.0, 0.0), "notch {notch}, a tool that may not plunge");
    }
}

/// A tool that may not plunge keeps each job that it has from the old start: with a lead that is made shorter, an extension before the lead-in, an
/// arc with a sweep limit and a deep cut too. It gets none over stock. In a bore its start stays. Outside, a tool that may plunge goes straight
/// down into stock on no more levels than from the old start.
#[test]
fn a_job_that_posts_from_its_old_start_posts() {
    let (mut kept, mut wrong) = (0, Vec::new());
    let kinds = [(0.0, 0.0, 12.0), (4.0, 0.0, 12.0), (0.0, 30.0, 12.0), (0.0, 0.0, 0.0)];
    for (name, part) in [("plate", plate(24)), ("notched", notched()), ("two parts", beside_a_second_part())] {
        for (edge, over_stock) in [(51.0, false), (120.0, true)] {
            for lead in [LEADS[0], LEADS[1], Lead::Arc { radius: 8.0 }, Lead::Perpendicular { length: 5.0 }] {
                for (side, climb) in [(Side::Outside, true), (Side::Outside, false), (Side::Inside, true), (Side::Inside, false)] {
                    for (ext_in, arc_sweep, bottom_z) in kinds {
                        let mut p = ContourParams { side, climb, bottom_z, stock_footprint: Some(square(-120.0, -120.0, edge, 120.0)), ..job(lead) };
                        (p.links.approach.ext_in, p.links.approach.arc_sweep) = (ext_in, arc_sweep);
                        p.links.approach.center_cutting = false;
                        let what = format!("{name}, the sheet ends at X{edge}, {lead:?}, {side:?}, climb {climb}, {ext_in} {arc_sweep} {bottom_z}");
                        let new = contour(&part, &p);
                        if let (Side::Inside, Ok(t)) = (side, &new) {
                            assert_eq!(ring_start(t), ring_start(&plunged(&part, &p)), "{what}");
                        }
                        let (old, new) = (contour(&part, &from_the_old_start(&part, &p)).is_ok(), new.is_ok());
                        kept += usize::from(old && new);
                        if old && !new || side == Side::Outside && over_stock && new && !old {
                            wrong.push(format!("{what}: {old} {new}"));
                        }
                        // The pick holds the start of one ring only, so this reads the parts with one.
                        p.links.approach.center_cutting = true;
                        if side == Side::Outside && name != "two parts" {
                            let old = from_the_old_start(&part, &p);
                            let (old, new) = (dives(&cut(&part, &old), &p), dives(&cut(&part, &p), &p));
                            if new.len() > old.len() {
                                wrong.push(format!("{what}: {new:.2?} mm, {old:.2?} from the old start"));
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(kept > 0 && wrong.is_empty(), "{kept} kept, {wrong:#?}");
}
