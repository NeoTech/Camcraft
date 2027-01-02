//! #8650: when a second plan is made ([`crossed_arcs`]) and when it is
//! taken ([`better`]), each condition alone, on made-up paths: a level at
//! Z -2 with an arc pass, a dive and the link from it to the pass start.

use super::*;
use crate::cl::{ArcPlane, PathBuilder};
use crate::tools::catalog;

const Z: f64 = -2.0;

fn tool(d: f64) -> Tool {
    let mut t = catalog().into_iter().find(|(n, _)| *n == "EM-0800-4FL").map(|(_, t)| t).expect("catalog end mill");
    (t.kind, t.diameter, t.corner_r) = (ToolKind::EndMill, d, 0.0);
    t
}

fn at(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// Dive at `dive`, link to (0, 0), the half circle to (10, 0) that bows to
/// Y 5, then back along Y 0 on a straight feed. Move 1 is the dive, move 2
/// the link and move 3 the arc.
fn level(dive: (f64, f64)) -> Toolpath {
    let mut b = PathBuilder::new(at(dive.0, dive.1, 5.0));
    b.push(MoveKind::Rapid, at(dive.0, dive.1, 1.0), None);
    b.push(MoveKind::Plunge, at(dive.0, dive.1, Z), Some(100.0));
    b.push(MoveKind::Feed, at(0.0, 0.0, Z), Some(500.0));
    b.push_arc(MoveKind::Feed, at(10.0, 0.0, Z), Some(500.0), Point2::new(5.0, 0.0), false);
    b.push(MoveKind::Feed, at(0.0, 0.0, Z), Some(500.0));
    b.push(MoveKind::Rapid, at(0.0, 0.0, 5.0), None);
    b.finish()
}

fn crossing(a: usize, b: usize) -> Warning {
    Warning::Crossing { moves: [a, b] }
}

#[test]
fn a_link_across_an_arc_gives_the_arcs_of_its_plane() {
    let mut path = level((3.0, 1.0));
    let mut below = level((3.0, 1.0));
    for m in &mut below.moves {
        m.from.z -= 1.0;
        m.to.z -= 1.0;
    }
    let arc = path.moves[3];
    assert!(arc.arc.is_some() && path.moves[2].arc.is_none());
    path.moves.extend(below.moves);
    assert_eq!(crossed_arcs(&path, &[crossing(2, 3)]), Some(vec![arc]), "the arc of that plane only");
    assert_eq!(crossed_arcs(&path, &[crossing(3, 2)]), Some(vec![arc]), "in either order");
    assert_eq!(crossed_arcs(&path, &[crossing(2, 3), Warning::EntryStandIn { at: 1, entries: 1 }]), Some(vec![arc]), "a finding that does not hold is not in the way");
}

#[test]
fn a_path_that_posts_or_is_held_for_more_is_not_planned_again() {
    let path = level((3.0, 1.0));
    assert_eq!(crossed_arcs(&path, &[]), None, "the post takes it");
    assert_eq!(crossed_arcs(&path, &[Warning::EntryStandIn { at: 1, entries: 1 }]), None, "a finding that does not hold");
    assert_eq!(crossed_arcs(&path, &[crossing(2, 3), Warning::Gouge { at: 3 }]), None, "held for a gouge too");
    assert_eq!(crossed_arcs(&path, &[crossing(2, 4)]), None, "two straight feeds");
    assert_eq!(crossed_arcs(&path, &[crossing(1, 3)]), None, "a dive is no link");
    assert_eq!(crossed_arcs(&path, &[crossing(2, 99)]), None, "no such move");
}

/// [`better`] for the held path of `dive` against `second`.
fn takes(second: Toolpath, warns: Vec<Warning>) -> bool {
    better(&(level((3.0, 1.0)), vec![crossing(2, 3), Warning::EntryStandIn { at: 1, entries: 1 }]), &(second, warns), &tool(6.0))
}

#[test]
fn a_clean_second_path_over_the_same_stock_is_taken() {
    assert!(takes(level((1.0, 0.0)), Vec::new()));
    assert!(takes(level((1.0, 0.0)), vec![Warning::EntryStandIn { at: 1, entries: 1 }]), "a finding that the first path has too");
}

#[test]
fn a_path_that_feeds_into_undeclared_carried_stock_is_held_for_more() {
    let (first, second) = ((level((3.0, 1.0)), vec![crossing(2, 3)]), (level((1.0, 0.0)), Vec::new()));
    assert!(to_plan_off(&first, |p| *p == second.0).is_some() && to_plan_off(&first, |p| *p == first.0).is_none(), "the first path is held for that too");
    assert!(taken(&first, &second, &tool(6.0), |p| *p == first.0), "no hold on the second path: `better` decides");
    assert!(!taken(&first, &second, &tool(6.0), |p| *p == second.0));
}

#[test]
fn a_second_path_that_is_held_or_says_more_is_not_taken() {
    let good = || level((1.0, 0.0));
    assert!(!takes(good(), vec![crossing(2, 3)]), "it is held for the same fault");
    assert!(!takes(good(), vec![Warning::EntryStandIn { at: 1, entries: 1 }, Warning::EntryStandIn { at: 9, entries: 1 }]), "one more finding of a kind");
    assert!(!takes(good(), vec![Warning::PlungeIntoStock { at: 1 }]), "a new kind of finding");
    let mut noted = good();
    noted.notes.push("entry: a second dive".into());
    assert!(!takes(noted, Vec::new()), "a new note");
    assert!(!takes(Toolpath::default(), Vec::new()), "no path");
}

#[test]
fn a_finding_of_the_second_path_is_one_of_the_first_with_no_worse_number() {
    use crate::verify::FallbackCause;
    let steep = |at, deg, mm| Warning::RampTooSteep { at, deg, limit_deg: 5.0, mm };
    let over = |at, measured_deg| Warning::EngagementExceeded { at, measured_deg, limit_deg: 40.0 };
    let short = |depth_mm, flute_mm| Warning::FluteShort { at: 2, flute_mm, depth_mm };
    let deep = |mm, limit_mm| Warning::PlungeTooDeep { at: 2, mm, limit_mm };
    let back = |areas, cause| Warning::StrategyFallback { at: 2, areas, cause };
    let left = |area_mm2| Warning::RestMaterialLeft { at: 2, area_mm2 };
    let scallop = |mm, gate_mm| Warning::Scallop { at: 2, mm, gate_mm };
    let hidden = |mm, x| Warning::BeyondReach { at: 2, mm, x, y: 0.0 };
    // The finding of the first path, one that is better, and those that are worse or another one.
    let rows = [
        (over(9, 41.0), over(3, 40.5), vec![over(9, 70.0), Warning::EngagementExceeded { at: 9, measured_deg: 41.0, limit_deg: 30.0 }]),
        (steep(9, 8.0, 1.0), steep(3, 7.0, 0.5), vec![steep(9, 8.1, 1.0), steep(9, 8.0, 1.1), steep(9, 8.1, 0.5)]),
        (short(20.0, 15.0), short(19.0, 15.0), vec![short(21.0, 15.0), short(20.0, 14.0)]),
        (deep(3.0, 2.0), deep(2.5, 2.0), vec![deep(3.1, 2.0), deep(3.0, 1.0)]),
        (left(4.0), left(3.0), vec![left(4.1)]),
        (scallop(0.05, 0.02), scallop(0.04, 0.02), vec![scallop(0.06, 0.02), scallop(0.05, 0.03)]),
        (hidden(1.0, 5.0), hidden(0.5, 5.0), vec![hidden(1.1, 5.0), hidden(1.0, 6.0)]),
        (back(2, FallbackCause::Adaptive), back(1, FallbackCause::Adaptive), vec![back(3, FallbackCause::Adaptive), back(2, FallbackCause::PassStart)]),
        (Warning::EntryStandIn { at: 9, entries: 2 }, Warning::EntryStandIn { at: 3, entries: 1 }, vec![Warning::EntryStandIn { at: 9, entries: 3 }]),
        (Warning::StandInDive { at: 9, dives: 2 }, Warning::StandInDive { at: 3, dives: 1 }, vec![Warning::StandInDive { at: 9, dives: 3 }]),
        (Warning::PlungeIntoStock { at: 9 }, Warning::PlungeIntoStock { at: 3 }, vec![Warning::CarvesRoundRecess { at: 9 }]),
        // A kind with no stated direction must be the same to the last field.
        (Warning::GrooveThreadPattern { at: 9 }, Warning::GrooveThreadPattern { at: 9 }, vec![Warning::GrooveThreadPattern { at: 3 }]),
    ];
    for (first, good, bad) in rows {
        assert!(!first.blocks_post(), "{first:?}: only these can stand on a path that the post takes");
        assert!(no_worse(&[first], &[first]) && no_worse(&[first], &[good]) && no_worse(&[first], &[]), "{first:?} -> {good:?}");
        assert!(!no_worse(&[first], &[first, good]), "{first:?}: one more of a kind");
        for w in bad {
            assert!(!no_worse(&[first], &[w]), "{first:?} -> {w:?}");
        }
    }
    let many = [over(1, 70.0), over(2, 41.0)];
    assert!(no_worse(&many, &[over(7, 41.0), over(8, 70.0)]) && no_worse(&many, &[over(7, 70.0), over(8, 41.0)]), "in any order");
    assert!(!no_worse(&many, &[over(7, 42.0), over(8, 43.0)]), "one partner for each");
    // The same through the choice itself.
    assert!(takes(level((1.0, 0.0)), vec![Warning::EntryStandIn { at: 5, entries: 1 }]));
    assert!(!takes(level((1.0, 0.0)), vec![Warning::EntryStandIn { at: 1, entries: 2 }]));
}

#[test]
fn a_note_at_another_spot_is_no_new_note() {
    let with = |x: f64, notes: &[&str]| {
        let mut p = level((x, 0.0));
        p.notes.extend(notes.iter().map(|n| (*n).to_owned()));
        p
    };
    let first = (with(3.0, &["entry: blocked - axial dive at (18.500, -4.000) (once)", "level Z 3.000: 2 lifts"]), vec![crossing(2, 3)]);
    let takes = |notes: &[&str]| better(&first, &(with(1.0, notes), Vec::new()), &tool(6.0));
    assert!(takes(&["entry: blocked - axial dive at (18.000, 4.215) (once)", "level Z 3.000: 2 lifts"]));
    assert!(takes(&["level Z 3.000: 2 lifts"]), "one note less");
    assert!(!takes(&["entry: blocked - axial dive at (18.000, 4.215) (twice)"]), "another word");
    assert!(!takes(&["level Z 3.000: 3 lifts"]), "another number that is no place");
    assert!(!takes(&["entry: blocked - axial dive at (1.0, 2.0) (once)", "entry: blocked - axial dive at (3.0, 4.0) (once)"]), "one more dive");
}

#[test]
fn a_second_path_that_cuts_deeper_or_leaves_more_is_not_taken() {
    // A dive outside the cover of the passes, 0.3 mm of new kerf.
    assert!(!takes(level((-0.3, 0.0)), Vec::new()), "stock that the first path leaves is cut");
    let mut deep = level((1.0, 0.0));
    deep.moves[1].to.z -= 0.05;
    assert!(!takes(deep, Vec::new()), "the dive goes 0.05 deeper");
    let mut short = level((1.0, 0.0));
    short.moves.remove(3);
    assert!(!takes(short, Vec::new()), "the arc pass is not cut");
}

#[test]
fn a_ball_nose_is_compared_with_its_own_shape() {
    let mut ball = tool(6.0);
    ball.kind = ToolKind::BallNose;
    let (off, on) = (level((3.0, 1.0)), level((1.0, 0.0)));
    assert!(same_stock(&off, &on, &tool(6.0)), "a flat tool's link lies in the kerf of the passes");
    assert!(!same_stock(&off, &on, &ball), "a ball's link cuts a groove of its own");
    assert!(same_stock(&level((3.0, 0.0)), &on, &ball));
}

#[test]
fn a_wall_that_moves_less_than_the_tolerance_is_the_same_stock() {
    let on = level((0.0, 0.0));
    for (x, same) in [(-0.005, true), (-0.009, true), (-0.02, false), (-0.1, false)] {
        assert_eq!(same_stock(&on, &level((x, 0.0)), &tool(6.0)), same, "deeper into the wall by {x}");
        assert_eq!(same_stock(&level((x, 0.0)), &on, &tool(6.0)), same, "less off the wall by {x}");
    }
}

#[test]
fn a_straight_wall_that_moves_two_hundredths_is_seen() {
    // The strip stands along X, or along Y: a grid along the axes can have no row in it.
    let quarter = |mut p: Toolpath| {
        for m in &mut p.moves {
            (m.from.x, m.from.y, m.to.x, m.to.y) = (-m.from.y, m.from.x, -m.to.y, m.to.x);
            if let Some(a) = &mut m.arc {
                (a.center.x, a.center.y) = (-a.center.y, a.center.x);
            }
        }
        p
    };
    let back = |y: f64| {
        let mut p = level((3.0, 0.0));
        assert!(p.moves[4].kind == MoveKind::Feed && p.moves[4].arc.is_none(), "the straight feed back");
        (p.moves[4].from.y, p.moves[4].to.y) = (y, y);
        p
    };
    let at_z = |x: f64, y: f64| Point3::new(x, y, Z);
    for turn in [false, true] {
        let at = |y: f64| if turn { quarter(back(y)) } else { back(y) };
        for (y, same) in [(-0.009, true), (-0.02, false), (-0.05, false)] {
            assert_eq!(same_stock(&at(0.0), &at(y), &tool(6.0)), same, "the wall cut {y} deeper, turned {turn}");
            assert_eq!(same_stock(&at(y), &at(0.0), &tool(6.0)), same, "{y} left on the wall, turned {turn}");
        }
        // Bent by 0.04 mm in its middle: no end of the strip shows it, and a grid along the wall has its first row past it.
        let mut bent = back(0.0);
        let mut second_half = bent.moves[4];
        bent.moves[4].to = at_z(5.0, -0.04);
        second_half.from = at_z(5.0, -0.04);
        bent.moves.insert(5, second_half);
        let bent = if turn { quarter(bent) } else { bent };
        assert!(!same_stock(&at(0.0), &bent, &tool(6.0)) && !same_stock(&bent, &at(0.0), &tool(6.0)), "bent, turned {turn}");
    }
}

/// An entry on an arc in XZ or YZ is in both paths, and one path cuts deeper beside it. Turned as an arc in XY the
/// entry was read as a long way round, 5.6 mm deep, and hid that cut.
#[test]
fn an_entry_arc_in_a_vertical_plane_hides_no_cut() {
    for yz in [false, true] {
        let to = |x: f64, y: f64, z: f64| if yz { at(y, x, z) } else { at(x, y, z) };
        let plane = if yz { ArcPlane::Yz } else { ArcPlane::Xz };
        let path = |deep: Option<(f64, f64)>| {
            let mut p = level((1.0, 0.0));
            let mut arc = Move::new(MoveKind::Feed, to(-10.0, 0.0, 2.0), to(-12.0, 0.0, 0.0), Some(100.0)).with_arc(Point2::new(-12.0, 2.0), !yz);
            arc.arc.as_mut().expect("an arc").plane = plane;
            p.moves.push(arc);
            p.moves.extend(deep.map(|(x, y)| Move::new(MoveKind::Plunge, to(x, y, 1.0), to(x, y, -1.0), Some(100.0))));
            p
        };
        assert!(same_stock(&path(None), &path(None), &tool(6.0)));
        for k in 0..=12 {
            for j in -4..=4 {
                let spot = (-20.0 + f64::from(k), f64::from(j));
                assert!(!same_stock(&path(None), &path(Some(spot)), &tool(6.0)), "yz {yz}: a cut to Z -1 at {spot:?} is not seen");
            }
        }
    }
}
