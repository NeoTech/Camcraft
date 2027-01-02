//! #8658: the flat turn of an extra pass's helix is flown where the helix
//! lands, in the helix's own sense, and the tool never flies back over
//! the "Do not touch" box to fly it.
//!
//! Provenance: the input of issue #8658, our own test; no vendor material.

use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::Link;
use camcraft_motion::machining2d::{Lead, contour_avoid};

use camcraft_motion::verify::verify_crossed_pairs;

use super::{LEAD, R, STEP, assert_safe, fault, item, params, places, square};

/// The flat turns of a path: each the index of its first arc. A flat turn
/// is two flat XY feed arcs at one Z about one centre that close on the
/// point where the first one starts.
fn flat_turns(t: &Toolpath) -> Vec<usize> {
    let flat = |m: &Move| m.kind == MoveKind::Feed && m.from.z == m.to.z && m.arc.is_some_and(|a| a.plane.is_xy());
    let m = &t.moves;
    (1..m.len().saturating_sub(1))
        .filter(|&i| flat(&m[i]) && flat(&m[i + 1]) && m[i].arc.map(|a| a.center) == m[i + 1].arc.map(|a| a.center))
        .filter(|&i| m[i + 1].to == m[i].from)
        .collect()
}

/// The helix arc that lands where the flat turn at `i` starts, at its Z.
fn lands(m: &Move, at: &Move) -> bool {
    m.kind == MoveKind::Feed && m.to == at.from && m.from.z > m.to.z && m.arc.is_some_and(|a| a.plane.is_xy())
}

/// The moves that come within the tool radius and the clearance of the
/// box at `(x, y)` (4 mm square), at any height: the air the tool flies
/// over the item.
fn over_item(t: &Toolpath, x: f64, y: f64) -> usize {
    let reach = R + 0.5;
    let near = |px: f64, py: f64| {
        let dx = (x - px).max(px - (x + 4.0)).max(0.0);
        let dy = (y - py).max(py - (y + 4.0)).max(0.0);
        dx.hypot(dy) <= reach
    };
    let comes = |m: &Move| {
        m.segments3(0.01).into_iter().any(|(a, b)| {
            let n = ((b.x - a.x).hypot(b.y - a.y) / 0.1).ceil().max(1.0) as usize;
            (0..=n).any(|k| {
                let s = k as f64 / n as f64;
                near(a.x + s * (b.x - a.x), a.y + s * (b.y - a.y))
            })
        })
    };
    t.moves.iter().filter(|m| comes(m)).count()
}

/// #8658: the extra pass's helix (radius 10 mm) leaves a sloped floor, and
/// the next level's helix must not cut under it deeper than a stepdown:
/// at plunge heights 0 to 3 mm. The box at each place is
/// pinned below (some places keep main's helix, #8807).
#[test]
fn the_helix_after_an_extra_pass_cuts_one_stepdown() {
    for plunge_height in [0.0, 1.0, 2.0, 3.0] {
        let mut p = params(Entry3D::Helix, Lead::Linear { length: 3.0 }, Link::Clearance);
        p.helix_radius = 10.0;
        p.links.approach.plunge_height = plunge_height;
        let t = contour_avoid(&square(20.0), &p, &item(-11.0, -10.0, -5.0)).expect("the input of issue #8658");
        assert_safe(&t, STEP, &format!("plunge height {plunge_height}"));
    }
}

/// The issue's case where the pass has gone on from its orbit to the
/// lead-in before the turn: the flat turn once flew back over the box
/// to the orbit (two more crossings than main, #8807's review). Now it
/// directly follows the helix's landing, and the path crosses the box
/// as often as with no flat turn.
#[test]
fn the_flat_turn_follows_the_helix_landing_with_no_flight_back_over_the_box() {
    for (radius, level) in [(10.0, Link::Clearance), (10.0, Link::Retract)] {
        let mut p = params(Entry3D::Helix, Lead::Linear { length: 3.0 }, level);
        p.helix_radius = radius;
        let (x, y) = (-5.0, -13.0);
        let t = contour_avoid(&square(20.0), &p, &item(x, y, -5.0)).expect("the helix with a straight lead");
        let what = format!("radius {radius}, {level:?}");
        assert_safe(&t, STEP, &what);
        let turns = flat_turns(&t);
        assert!(!turns.is_empty(), "{what}: the extra pass has its flat turn");
        for &i in &turns {
            assert!(lands(&t.moves[i - 1], &t.moves[i]), "{what}: the flat turn at move {i} follows its helix's landing");
        }
        let mut cut = t.clone();
        for &i in turns.iter().rev() {
            cut.moves.drain(i..i + 2);
        }
        assert!(cut.is_chained(), "{what}: the turns stand in the chain where the tool already was");
        let crossed = |t: &Toolpath| t.moves.iter().filter(|m| m.kind == MoveKind::Rapid).count();
        assert_eq!(crossed(&t), crossed(&cut), "{what}: the flat turn adds no rapid");
        assert_eq!(over_item(&t, x, y), over_item(&cut, x, y), "{what}: the flat turn adds no move over the box");
    }
}

/// The flat turn runs in the helix's own sense, climb or conventional,
/// with the helix clockwise or not, and with the box at each place.
#[test]
fn the_flat_turn_runs_in_the_sense_of_its_helix() {
    for helix_cw in [false, true] {
        let mut p = params(Entry3D::Helix, Lead::Linear { length: 3.0 }, Link::Clearance);
        p.helix_radius = 10.0;
        p.links.approach.helix_cw = helix_cw;
        let mut seen = 0;
        for (x, y) in places() {
            let t = contour_avoid(&square(20.0), &p, &item(x, y, -5.0)).expect("a path at each place");
            for i in flat_turns(&t) {
                let (helix, turn) = (&t.moves[i - 1], &t.moves[i]);
                let sense = |m: &Move| m.arc.map(|a| a.ccw);
                assert_eq!(sense(helix), Some(!helix_cw), "({x}, {y}): the helix keeps its own sense");
                assert_eq!(sense(turn), sense(helix), "({x}, {y}), cw {helix_cw}: move {i} turns against its helix");
                assert_eq!(sense(&t.moves[i + 1]), sense(helix), "({x}, {y}), cw {helix_cw}: move {} turns against its helix", i + 1);
                seen += 1;
            }
        }
        assert!(seen > 0, "cw {helix_cw}: some place has a flat turn");
    }
}

/// #8807: a flat turn would make a crossing pair by law (a) where a flat
/// feed at its Z runs through the orbit's circle (the pass's own link to
/// its lead-in, or a lead or ring of another level at that plane); the
/// sloped helix of main only grazed that plane. Such a pass keeps main's
/// helix: the path holds no pair that the same path without its flat
/// turns lacks, over radii 1 to 14 mm, three leads and three level links
/// at places where a turn once crossed.
#[test]
fn a_flat_turn_makes_no_crossing_pair() {
    let leads = [Lead::Linear { length: 3.0 }, Lead::Arc { radius: 2.0 }, Lead::None];
    let mut seen = 0;
    for radius in [1.0, 3.0, 6.0, 10.0, 14.0] {
        for lead in leads {
            for level in [Link::Clearance, Link::Retract, Link::KeepDown] {
                let mut p = params(Entry3D::Helix, lead, level);
                p.helix_radius = radius;
                for (x, y) in [(-8.0, -13.0), (-8.0, -10.0), (-5.0, -7.0), (-2.0, -7.0), (1.0, -10.0), (4.0, -13.0), (4.0, 5.0), (7.0, 2.0)] {
                    let t = contour_avoid(&square(20.0), &p, &item(x, y, -5.0)).expect("a path at each place");
                    let turns = flat_turns(&t);
                    let mut bare = t.clone();
                    for &i in turns.iter().rev() {
                        bare.moves.drain(i..i + 2);
                    }
                    let shift = |k: usize| k - 2 * turns.iter().filter(|&&i| i < k).count();
                    let ours = |k: usize| turns.iter().any(|&i| k == i || k == i + 1);
                    let pairs = verify_crossed_pairs(&t, 0.01);
                    let what = format!("radius {radius}, {lead:?}, {level:?}, box at ({x}, {y})");
                    assert!(!pairs.iter().any(|&[a, b]| ours(a) || ours(b)), "{what}: a flat turn crosses a feed: {pairs:?}");
                    let pairs: Vec<[usize; 2]> = pairs.iter().map(|&[a, b]| [shift(a), shift(b)]).collect();
                    assert_eq!(pairs, verify_crossed_pairs(&bare, 0.01), "{what}: the pairs are those of the path without its turns");
                    seen += turns.len();
                }
            }
        }
    }
    assert!(seen > 0, "some pass has its flat turn");
}

/// The box at each place, radius 10 mm: one stepdown, but at the places
/// where the extra pass's link to its lead-in runs through the orbit's
/// circle at its plane. There the pass keeps main's helix with no flat
/// turn (#8807), so the next level cuts what main cuts.
#[test]
fn the_box_at_each_place_cuts_one_stepdown_or_keeps_mains_helix() {
    let mut p = params(Entry3D::Helix, Lead::Linear { length: 3.0 }, Link::Clearance);
    p.helix_radius = 10.0;
    let kept = [(1.0, -13.0), (4.0, -13.0), (4.0, -10.0), (4.0, 5.0), (7.0, -13.0), (7.0, -10.0), (7.0, -7.0), (7.0, 2.0)];
    let mut over = Vec::new();
    for (x, y) in places() {
        let t = contour_avoid(&square(20.0), &p, &item(x, y, -5.0)).expect("a path at each place");
        if fault(&t, STEP).is_some() {
            assert!(flat_turns(&t).is_empty(), "({x}, {y}): over a stepdown with a flat turn");
            over.push((x, y));
        }
    }
    assert_eq!(over, kept, "the places that keep main's helix");
}

/// #8807: the last level's extra pass onto Z-4 stands beside the orbit of
/// the level before, whose turn at Z-4 crosses its circle. So it keeps no
/// turn and leaves the slope of its helix. The turn of its next pass, onto
/// Z-8, once went through that slope: 4.85 mm at a 4 mm stepdown, where main
/// cuts 4 mm.
#[test]
fn a_pass_with_no_turn_gives_its_slope_to_no_later_turn() {
    for lead in [Lead::Linear { length: 3.0 }, LEAD] {
        let mut p = params(Entry3D::Helix, lead, Link::Clearance);
        (p.helix_radius, p.bottom_z) = (6.0, -12.0);
        let t = contour_avoid(&square(20.0), &p, &item(0.0, -6.0, -5.0)).expect("three levels beside the box");
        assert_safe(&t, STEP, &format!("{lead:?}"));
        assert_eq!(flat_turns(&t).len(), 1, "{lead:?}: the level before keeps its turn");
    }
}

/// #8807: a later level's extra passes come back to the planes of the ones
/// before, at a new place. Their feeds once crossed the turns there, and
/// main has no crossing on these paths: a hold of the post for no reason.
#[test]
fn a_flat_turn_is_crossed_by_no_feed_of_a_later_level() {
    let (sn, cs) = 50.0_f64.to_radians().sin_cos();
    let turned = [(-19.0, -15.0), (19.0, -15.0), (19.0, 15.0), (-19.0, 15.0)].map(|(x, y)| Point2::new(x * cs - y * sn, x * sn + y * cs));
    let pocket = Region::new(vec![Loop::new(turned.to_vec()).unwrap()]).unwrap();
    for (level, x, y) in [(Link::Retract, -3.0, -9.0), (Link::Retract, -5.0, -7.0), (Link::Clearance, -5.0, -9.0)] {
        let mut p = params(Entry3D::Helix, Lead::Perpendicular { length: 2.5 }, level);
        (p.helix_radius, p.stepdown) = (4.0, 1.0);
        let t = contour_avoid(&pocket, &p, &item(x, y, -5.4)).expect("a turned pocket with a box in it");
        assert_eq!(verify_crossed_pairs(&t, 0.01), Vec::<[usize; 2]>::new(), "{level:?}, box at ({x}, {y})");
    }
}

/// #8807: the planner does not know each clamp, and a clamp can be moved after the plan.
/// So a turn goes only where the tool goes on main's path too: each point of the turn is
/// over a point of the rest of the path, which is at its height or lower.
#[test]
fn a_flat_turn_goes_nowhere_where_main_does_not_go() {
    let points = |m: &Move| m.segments3(0.0002).into_iter().flat_map(|(a, b)| (0..=4).map(move |k| f64::from(k) / 4.0).map(move |s| [a.x + s * (b.x - a.x), a.y + s * (b.y - a.y), a.z + s * (b.z - a.z)])).collect::<Vec<_>>();
    let mut turns = Vec::new();
    for radius in [3.0, 6.0, 10.0] {
        let mut p = params(Entry3D::Helix, Lead::Linear { length: 3.0 }, Link::Clearance);
        p.helix_radius = radius;
        let mut seen = 0;
        for (x, y) in places() {
            let t = contour_avoid(&square(20.0), &p, &item(x, y, -5.0)).expect("a path at each place");
            let own = flat_turns(&t);
            let of_a_turn = |k: usize| own.iter().any(|&i| k == i || k == i + 1);
            let rest: Vec<[f64; 3]> = t.moves.iter().enumerate().filter(|&(k, m)| !of_a_turn(k) && m.kind == MoveKind::Feed).flat_map(|(_, m)| points(m)).collect();
            for q in own.iter().flat_map(|&i| &t.moves[i..i + 2]).flat_map(points) {
                assert!(rest.iter().any(|r| r[2] <= q[2] + 1e-6 && (r[0] - q[0]).hypot(r[1] - q[1]) < 0.12), "radius {radius}, box at ({x}, {y}): only the turn goes to {q:?}");
            }
            seen += own.len();
        }
        turns.push(seen);
    }
    assert!(turns[2] > 0, "some pass has its flat turn: {turns:?}");
}
