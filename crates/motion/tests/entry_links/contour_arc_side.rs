//! #8273: with `Approach::arc_side` a ring that goes down on an arc starts in the middle of a straight side along X or Y, and each level goes
//! down on one G18 or G19 arc. Without it, and where no side has room for the lead and the arc, the start is the usual one.
//!
//! Provenance: the job of the issue and our own outlines. No vendor material consulted.
//!
//! Gate map: covers camcraft_motion::machining2d (contour, contour_start, contour_start_arc, lead_fit).

use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::entry_arc::OBLIQUE_ARC_NOTE;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::{Approach, Link, Links};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour};

const LEVELS: usize = 4;
const ARC: Lead = Lead::Arc { radius: 3.0 };

fn region(at: impl IntoIterator<Item = (f64, f64)>) -> Region {
    Region::new(vec![Loop::new(at.into_iter().map(|(x, y)| Point2::new(x, y)).collect()).unwrap()]).unwrap()
}

/// The plate of the issue, `w` x `h` with corners R8 of 24 chords.
fn plate(w: f64, h: f64) -> Region {
    let (a, b) = (0.5 * w - 8.0, 0.5 * h - 8.0);
    let corner = |(x, y, from): (f64, f64, f64)| (0..=24).map(move |k| { let t = (from + 3.75 * f64::from(k)).to_radians(); (x + 8.0 * t.cos(), y + 8.0 * t.sin()) });
    region([(a, b, 0.0), (-a, b, 90.0), (-a, -b, 180.0), (a, -b, 270.0)].into_iter().flat_map(corner))
}

/// D6 from Z20 to Z12 in steps of 2, down on the Arc entry, with the start on side number `side`.
fn job(lead: Lead, side: u8) -> ContourParams {
    ContourParams {
        tool_diameter: 6.0, stock_to_leave: 0.0, clearance_z: 40.0, retract_z: 30.0, top_z: 20.0, bottom_z: 12.0, stepdown: 2.0, feed: 1000.0,
        plunge_feed: 300.0, climb: true, side: Side::Outside, lead, tolerance: 0.01, tab_count: 0, tab_width: 5.0, tab_height: 1.0,
        entry: Entry3D::Arc, helix_radius: 2.0, blend_turns: false, blend_radius: None,
        links: Links { level: Link::Retract, approach: Approach { arc_side: side, ..Approach::DEFAULT }, ..Links::PLANAR },
        picks: Default::default(), stock_footprint: None, stock_solid: None,
    }
}

fn cut(part: &Region, p: &ContourParams) -> Toolpath {
    let t = contour(part, p).expect("a contour");
    assert!(t.is_chained() && t.all_finite());
    t
}

fn is_chords(t: &Toolpath) -> bool {
    t.notes.iter().any(|n| n == OBLIQUE_ARC_NOTE)
}

/// The arcs down in the plane of Z and an axis.
fn arcs(t: &Toolpath) -> Vec<&Move> {
    t.moves.iter().filter(|m| m.to.z < m.from.z && m.arc.is_some_and(|a| !a.plane.is_xy())).collect()
}

/// Where the ring of the first level starts: the end of the lead-in, which has one move here.
fn start(t: &Toolpath) -> (f64, f64) {
    let flat = |m: &Move| m.kind == MoveKind::Feed && m.from.z == m.to.z;
    let m = t.moves.iter().find(|m| flat(m)).expect("a lead-in");
    (m.to.x, m.to.y)
}

#[test]
fn each_level_of_the_reported_plate_goes_down_on_one_arc() {
    let part = plate(100.0, 60.0);
    for (lead, climb) in [(ARC, true), (ARC, false), (Lead::Perpendicular { length: 5.0 }, true)] {
        let p = |side| ContourParams { climb, ..job(lead, side) };
        let usual = cut(&part, &p(0));
        assert!(is_chords(&usual) && arcs(&usual).is_empty(), "{lead:?}: {:?}", usual.notes);
        let mut starts = Vec::new();
        for side in 1..=4 {
            let t = cut(&part, &p(side));
            assert!(!is_chords(&t) && arcs(&t).len() == LEVELS, "{lead:?} side {side}: {:?}", t.notes);
            starts.push(start(&t));
        }
        // The two long sides, then the two short ones.
        for (two, want) in starts.chunks_mut(2).zip([[(0.0, -33.0), (0.0, 33.0)], [(-53.0, 0.0), (53.0, 0.0)]]) {
            two.sort_by(|a, b| a.partial_cmp(b).unwrap());
            assert_eq!(two, want, "{lead:?} climb {climb}");
        }
        // There is no fifth side: the path is the usual one.
        assert_eq!(cut(&part, &p(5)).moves, usual.moves);
    }
}

#[test]
fn a_pocket_goes_down_on_one_arc_too() {
    let part = plate(100.0, 60.0);
    let p = |side| ContourParams { side: Side::Inside, climb: false, ..job(ARC, side) };
    assert!(is_chords(&cut(&part, &p(0))));
    let t = cut(&part, &p(1));
    assert!(!is_chords(&t) && arcs(&t).len() == LEVELS, "{:?}", t.notes);
    assert_eq!(start(&t).0, 0.0);
}

/// Another entry first, and the arc between the levels only.
#[test]
fn an_arc_between_the_levels_is_one_arc() {
    let part = plate(100.0, 60.0);
    let p = |side| {
        let mut p = job(ARC, side);
        (p.entry, p.links.transition) = (Entry3D::Plunge, Some(Entry3D::Arc));
        p
    };
    assert!(is_chords(&cut(&part, &p(0))));
    let t = cut(&part, &p(1));
    assert!(!is_chords(&t) && arcs(&t).len() >= LEVELS - 1, "{:?}", t.notes);
}

/// "Axis-aligned start" gives one arc on the side that it finds, so the ring stays there.
#[test]
fn a_ring_that_goes_down_on_one_arc_keeps_its_start() {
    let part = plate(100.0, 60.0);
    let p = |side| {
        let mut p = job(ARC, side);
        p.links.approach.axis_start = true;
        p
    };
    let usual = cut(&part, &p(0));
    assert_eq!((is_chords(&usual), arcs(&usual).len()), (false, LEVELS), "{:?}", usual.notes);
    for side in 1..=4 {
        assert_eq!(cut(&part, &p(side)).moves, usual.moves, "side {side}");
    }
}

#[test]
fn a_part_with_no_side_along_an_axis_keeps_its_start() {
    let (s, c) = 20.0_f64.to_radians().sin_cos();
    let turned = region([(-50.0, -30.0), (50.0, -30.0), (50.0, 30.0), (-50.0, 30.0)].map(|(x, y)| (c * x - s * y, s * x + c * y)));
    let usual = cut(&turned, &job(ARC, 0));
    assert!(is_chords(&usual));
    assert_eq!(cut(&turned, &job(ARC, 1)).moves, usual.moves);
}

/// A round part of 40 sides with one short flat of 6 mm along X. Each other side is longer, and none of them is along an axis.
#[test]
fn a_short_side_along_an_axis_is_found_among_many_longer_ones() {
    let corner = |k: u32| { let t = (9.0 * f64::from(k) + 1.0).to_radians(); (60.0 * t.cos(), 60.0 * t.sin()) };
    // The corner at 91 degrees gives way to the flat.
    let flat = [(2.0, 59.9), (-4.0, 59.9)];
    let part = region((0..10).map(corner).chain(flat).chain((11..40).map(corner)));
    assert!(is_chords(&cut(&part, &job(ARC, 0))));
    let t = cut(&part, &job(ARC, 1));
    assert!(!is_chords(&t) && arcs(&t).len() == LEVELS, "{:?}", t.notes);
    assert_eq!(start(&t), (-1.0, 62.9));
}

/// 100 x 60 with a notch of this width in the middle of its upper side, down to `floor`.
fn notched(width: f64, floor: f64) -> Region {
    let x = 0.5 * width;
    region([(-50.0, -30.0), (50.0, -30.0), (50.0, 30.0), (x, 30.0), (x, floor), (-x, floor), (-x, 30.0), (-50.0, 30.0)])
}

/// Where the ring starts on side number `side`, and its arcs.
fn on_side(part: &Region, lead: Lead, side: u8) -> ((f64, f64), usize) {
    let t = cut(part, &job(lead, side));
    (start(&t), arcs(&t).len())
}

/// Two sides of one length, the left one first.
fn two(part: &Region, lead: Lead, sides: [u8; 2]) -> [((f64, f64), usize); 2] {
    let mut at = sides.map(|side| on_side(part, lead, side));
    at.sort_by(|a, b| a.partial_cmp(b).unwrap());
    at
}

/// Across a notch of 12 mm there is no room for the lead of 3 mm and the arc after it. So its two sides of 42 mm are left out: after the lower
/// side and the two outer ones come the two halves of the upper side, and then the floor of the notch.
#[test]
fn a_side_with_no_room_is_left_out() {
    let part = notched(12.0, -12.0);
    let on = |x: f64, y: f64| ((x, y), LEVELS);
    assert_eq!(on_side(&part, ARC, 1), on(0.0, -33.0));
    assert_eq!(two(&part, ARC, [2, 3]), [on(-53.0, 0.0), on(53.0, 0.0)]);
    assert_eq!(two(&part, ARC, [4, 5]), [on(-28.0, 33.0), on(28.0, 33.0)]);
    assert_eq!(on_side(&part, ARC, 6), on(0.0, -9.0));
    assert_eq!(on_side(&part, ARC, 7), on_side(&part, ARC, 0));
}

/// Across a notch of 16 mm the tool can go 10 mm, and the lead of 3 mm and the arc of 4.5 mm have room. On the ring its sides have 43 mm, and
/// come before the two halves of the upper side with 42 mm.
#[test]
fn a_side_with_just_enough_room_is_taken() {
    assert_eq!(two(&notched(16.0, -16.0), ARC, [4, 5]), [((-5.0, 8.5), LEVELS), ((5.0, 8.5), LEVELS)]);
}

/// Across a notch of 24 mm the tool can go 18 mm. The lead of 20 mm would fit there at a half of its length only, so these sides are left out too.
#[test]
fn a_side_where_the_lead_gets_shorter_is_left_out() {
    assert_eq!(two(&notched(24.0, -14.0), Lead::Perpendicular { length: 20.0 }, [4, 5]), [((-31.0, 33.0), LEVELS), ((31.0, 33.0), LEVELS)]);
}
