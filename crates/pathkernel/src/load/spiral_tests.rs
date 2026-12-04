//! Unit pins of the spiral walk (#3933): a revolution that cannot stay in
//! its band breaks the spiral, and the break is recorded and named.

use super::{Node, SPIRAL_BREAK, Walk, chain, with_breaks};
use crate::Point2;
use crate::load::spiral_morph::densify;
use crate::verdict::{Fallback, Gap, Stage, Verdict};

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Point2> {
    densify(&[Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)], 0.25)
}

fn walk() -> Walk {
    Walk { fine: 0.25, band: None, refused: None, breaks: Vec::new(), done: Vec::new(), cur: Vec::new(), core: Vec::new(), k: 0, at: None }
}

/// Three nested levels whose deepest one reaches past the level above it:
/// the revolution out of it leaves its band, so the spiral breaks once.
/// The next ring starts a cut of its own, and the spiral still ends on the
/// wall seam.
#[test]
fn a_revolution_out_of_its_band_breaks_the_spiral_and_is_recorded() {
    let nodes = vec![
        Node { level: 0, pts: rect(-10.0, -10.0, 10.0, 10.0), children: vec![1] },
        Node { level: 1, pts: rect(-3.0, -3.0, 3.0, 3.0), children: vec![2] },
        Node { level: 2, pts: rect(-1.0, -1.0, 5.0, 1.0), children: vec![] },
    ];
    let mut w = walk();
    let seam = chain(&nodes, 0, &mut w, 0).unwrap();
    w.cut();
    assert_eq!(w.breaks.len(), 1, "one break: {:?}", w.breaks);
    assert_eq!(w.done.len(), 2, "the break starts a new cut");
    let end = *w.done[1].pts.last().unwrap();
    assert!((end.x - nodes[0].pts[seam].x).hypot(end.y - nodes[0].pts[seam].y) < 1e-9, "the spiral ends on the wall seam");
}

/// Nested square levels: no break, one cut from the core to the wall.
#[test]
fn nested_levels_make_one_spiral_with_no_break() {
    let nodes = vec![
        Node { level: 0, pts: rect(-10.0, -10.0, 10.0, 10.0), children: vec![1] },
        Node { level: 1, pts: rect(-6.0, -6.0, 6.0, 6.0), children: vec![2] },
        Node { level: 2, pts: rect(-2.0, -2.0, 2.0, 2.0), children: vec![] },
    ];
    let mut w = walk();
    chain(&nodes, 0, &mut w, 0).unwrap();
    w.cut();
    assert!(w.breaks.is_empty() && w.done.len() == 1);
}

/// A break is named on the status line with its count and place, and
/// (#3933, decision of 2026-11-29) marks the result incomplete: one named
/// gap at each break, with the break reason; the result is not postable.
/// No break adds no note and keeps the result done; a fallback stays
/// named; a refusal stays a refusal.
#[test]
fn a_break_is_named_on_the_status_line() {
    let at = [Point2::new(1.0, 2.0), Point2::new(3.0, 4.0)];
    let named = with_breaks(Verdict::done(()), &at).unwrap();
    assert!(!named.postable(), "a spiral break is never posted as done");
    let Verdict::Incomplete { notes, gaps, .. } = named else { panic!("a break marks the result incomplete") };
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].text(), format!("offset spiral: 2 break(s), the first at (1.000, 2.000): {SPIRAL_BREAK}"));
    assert_eq!(gaps.list().len(), 2, "one gap for each break");
    for (g, p) in gaps.list().iter().zip(at) {
        assert_eq!((g.at(), g.why(), g.area_mm2()), (p, Some(SPIRAL_BREAK), 0.0));
    }
    let Verdict::Done { notes, .. } = with_breaks(Verdict::done(()), &[]).unwrap() else { panic!("no break stays done") };
    assert!(notes.is_empty(), "no break, no note");
    let fb = Fallback::new(Stage::Load, "a", "b", "why").unwrap();
    let Verdict::Incomplete { notes, .. } = with_breaks(Verdict::done(()).with_fallback(fb), &at[..1]).unwrap() else { panic!() };
    assert!(notes.iter().any(|n| n.text() == "b instead of a: why"), "the fallback stays named: {notes:?}");
    let refused: Verdict<()> = Verdict::Refused(crate::verdict::Refusal::new(Stage::Load, "x"));
    assert!(matches!(with_breaks(refused, &at[..1]).unwrap(), Verdict::Refused(_)));
}

/// A break on an incomplete result adds its gaps to the gaps there.
#[test]
fn a_break_adds_to_the_gaps_of_an_incomplete_result() {
    let area = Gap::new(0.5, Point2::new(0.0, 0.0)).unwrap();
    let v = Verdict::incomplete(Stage::Guide, (), vec![area]).unwrap();
    let Verdict::Incomplete { gaps, .. } = with_breaks(v, &[Point2::new(1.0, 1.0)]).unwrap() else { panic!() };
    assert_eq!(gaps.list().iter().map(|g| g.why()).collect::<Vec<_>>(), [None, Some(SPIRAL_BREAK)]);
}
