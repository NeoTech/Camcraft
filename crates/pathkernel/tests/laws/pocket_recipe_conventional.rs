//! #7795: the pocket recipe with conventional milling. The rings are the
//! rings of climb milling, read the other way round: the load reading, the
//! link of each cut and the finish laps (clockwise, the leads on the right)
//! are of those reversed cuts. The entry does not change. The zigzag rows
//! have no conventional side and are refused by name.
//! Provenance: our own laws, specced from the issue's "Done means";
//! climb and conventional milling as in any machining handbook.

use super::boundary_field::{STEP, circle, p};
use super::pocket_recipe::{plan_of, recipe, refused, setup};
use camcraft_pathkernel::load::PLAN_TOL;
use camcraft_pathkernel::order::Direction;
use camcraft_pathkernel::recipe_pocket::{Fill, PocketKind, PocketPlan, RECIPE_ROWS_DIRECTION};
use camcraft_pathkernel::{Point2, Stage, Verdict};

/// Twice the signed area of a closed polyline: above 0 counter-clockwise.
fn area2(pts: &[Point2]) -> f64 {
    pts.iter().zip(pts.iter().cycle().skip(1)).map(|(a, b)| a.x * b.y - b.x * a.y).sum()
}

fn planned(outer: Vec<Point2>, direction: Direction) -> PocketPlan {
    let s = setup(outer, vec![], p(0.0, 0.0));
    let mut rc = recipe(&s, PocketKind::OffsetRings);
    rc.direction = direction;
    match plan_of(&rc) {
        Verdict::Done { out, fallbacks, .. } if fallbacks.is_empty() => out,
        v => panic!("{direction:?} is planned in full: {:?}", v.out().map(|_| "a fallback")),
    }
}

#[test]
fn pocket_recipe_conventional_reads_the_rings_the_other_way_round_and_laps_clockwise() {
    for outer in [circle(p(0.0, 0.0), 25.0), circle(p(0.0, 0.0), 17.3)] {
        let climb = planned(outer.clone(), Direction::Climb);
        let conv = planned(outer, Direction::Conventional);
        // The same rings and the same entry: only the way round changes.
        assert_eq!(climb.fill, conv.fill, "the guide is not changed");
        assert_eq!(climb.entry, conv.entry, "the helix is that of climb milling");
        assert!(matches!(conv.fill, Fill::Rings(_)));
        // The cuts read: each ring reversed from the same start, clockwise.
        assert_eq!(climb.cuts.len(), conv.cuts.len());
        for (a, b) in climb.cuts.iter().zip(&conv.cuts) {
            assert_eq!(a.iter().rev().copied().collect::<Vec<_>>(), *b, "the ring the other way round");
            assert!(area2(a) > 0.0 && area2(b) < 0.0, "climb counter-clockwise, conventional clockwise");
        }
        // The load reading of the reversed cuts is within the step.
        let l = &conv.load;
        assert!(l.worst <= STEP * (1.0 + PLAN_TOL) && l.resolution < STEP * PLAN_TOL, "load {} (resolution {})", l.worst, l.resolution);
        assert_eq!(climb.hops, conv.hops, "a reversed ring keeps its start point, so each hop is the same");
        // The finish laps: the same loop, clockwise, each lead on the right.
        let (a, b) = (climb.finish.as_ref().expect("climb laps"), conv.finish.as_ref().expect("conventional laps"));
        assert_eq!(a.laps.len(), b.laps.len());
        for (la, lb) in a.laps.iter().zip(&b.laps) {
            assert!(area2(la.lap()) > 0.0, "climb laps counter-clockwise");
            assert!(area2(lb.lap()) < 0.0, "conventional laps clockwise");
            assert!((area2(la.lap()) + area2(lb.lap())).abs() < 1e-6 * area2(la.lap()), "the same loop");
            // A lead on the right of a clockwise lap turns clockwise into it.
            let lead = lb.lead_in();
            let (u, v) = (lead[0], lead[lead.len() / 2]);
            let w = lead[lead.len() - 1];
            assert!((v.x - u.x) * (w.y - v.y) - (v.y - u.y) * (w.x - v.x) < 0.0, "the lead in turns clockwise");
        }
        assert_eq!(conv.arcs.len(), b.laps.len(), "one fit for each lap");
    }
}

#[test]
fn pocket_recipe_conventional_zigzag_rows_are_refused_by_name() {
    let s = setup(circle(p(0.0, 0.0), 25.0), vec![], p(0.0, 0.0));
    let mut rc = recipe(&s, PocketKind::Zigzag { angle_deg: 0.0 });
    rc.direction = Direction::Conventional;
    let e = refused(&rc);
    assert_eq!((e.stage(), e.reason()), (Stage::Recipe, RECIPE_ROWS_DIRECTION));
}
