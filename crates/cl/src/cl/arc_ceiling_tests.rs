//! The arc ceiling (#10285): the builder gives an arc over a radius of 100 m
//! as chords that no output can tell from it, keeps every smaller arc, and
//! an arc that comes from elsewhere is refused by name.
//!
//! Provenance: our own invariants; the bow of an arc over its chord is
//! elementary plane geometry.

use super::*;
use crate::geo2d::Point2;
use crate::geometry::Point3;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// One arc of radius `r` from (0, 0, 0) over a chord of `len` along +X that
/// rises by 1 mm, with its centre left of travel for `ccw`.
fn built(r: f64, len: f64, ccw: bool) -> (Toolpath, Point2) {
    let half = 0.5 * len;
    let h = (r * r - half * half).sqrt();
    let c = Point2::new(half, if ccw { h } else { -h });
    let mut b = PathBuilder::new(p(0.0, 0.0, 0.0));
    b.push_arc(MoveKind::Feed, p(len, 0.0, 1.0), Some(500.0), c, ccw);
    (b.finish(), c)
}

/// The words of the issue: a straight step of 1.7 mm about a centre 2.1e14 mm off.
#[test]
fn a_straight_step_about_a_far_centre_is_one_feed() {
    let (from, to) = (p(11.09, 29.592, -2.5), p(9.9, 28.401, -2.5));
    let c = Point2::new(211_197_439_198_536.1, -211_197_439_198_537.0);
    let mut b = PathBuilder::new(from);
    b.push_arc(MoveKind::Feed, to, Some(1200.0), c, true);
    let t = b.finish();
    assert_eq!(t.moves, [Move::new(MoveKind::Feed, from, to, Some(1200.0))]);
}

#[test]
fn an_arc_up_to_the_ceiling_stays_an_arc() {
    for (r, len) in [(3.0, 2.0), (1000.0, 300.0), (3000.0, 1.0), (20_000.0, 300.0), (99_999.0, 5.0)] {
        for ccw in [true, false] {
            let (t, c) = built(r, len, ccw);
            assert_eq!((t.moves.len(), t.arc_count()), (1, 1), "R{r} over {len}");
            let Some(a) = t.moves[0].arc else { panic!("an arc") };
            assert_eq!((a.center.x, a.center.y, a.ccw), (lattice(c.x), lattice(c.y), ccw), "the circle stays");
            assert_eq!(move_refusal(&t.moves[0]), None, "R{r}: a program can state it");
        }
    }
}

/// Just at the ceiling the rounding of the centre decides nothing: what the
/// builder gives is never refused, on the grid of the path and on that of a
/// saved stream (one micrometre).
#[test]
fn an_arc_of_100_m_give_or_take_a_grid_step_is_never_refused() {
    let (mut arcs, mut chords) = (0, 0);
    for step in [-1.0, 0.0, 1.0] {
        for k in 0..2000 {
            let k = f64::from(k);
            let (t, _) = built(ARC_RADIUS_MAX + step * 1e-6, 1.0 + 0.013_7 * k, k % 2.0 == 0.0);
            for m in &t.moves {
                assert_eq!(move_refusal(m), None, "{m:?}");
                let Some(a) = m.arc else { continue };
                let um = |v: f64| (v * 1e3).round() / 1e3;
                let (from, to) = (p(um(m.from.x), um(m.from.y), 0.0), p(um(m.to.x), um(m.to.y), 0.0));
                assert_eq!(arc_refusal(from, to, Point2::new(um(a.center.x), um(a.center.y)), a.plane), None, "{m:?}");
            }
            *(if t.arc_count() == 1 { &mut arcs } else { &mut chords }) += 1;
        }
    }
    assert!(arcs > 2000 && chords > 2000, "both sides are read: {arcs} arcs, {chords} rows of chords");
}

/// R150 m over 200 mm has a bow of 0.033 mm: one straight move would lose it.
/// 5 m of it is no flat arc any more: a parabola would stand 0.003 mm off.
#[test]
fn an_arc_over_the_ceiling_is_chords_with_a_bow_of_five_nanometres() {
    let r = 150_000.0;
    for (len, ccw) in [(200.0, true), (200.0, false), (5000.0, true), (5000.0, false)] {
        let (t, c) = built(r, len, ccw);
        assert_eq!(t.arc_count(), 0);
        assert!(t.is_chained());
        assert_eq!(t.moves.len(), if len < 201.0 { 82 } else { 2042 }, "one chord for each 2.45 mm");
        assert_eq!(t.moves.last().map(|m| m.to), Some(p(len, 0.0, 1.0)), "the end stays exact");
        for m in &t.moves {
            let off = |x: f64, y: f64| (x - c.x).hypot(y - c.y) - r;
            assert!(off(m.to.x, m.to.y).abs() < 1e-6, "a joint is on the circle: {}", off(m.to.x, m.to.y));
            let mid = off(0.5 * (m.from.x + m.to.x), 0.5 * (m.from.y + m.to.y));
            assert!((-2.0 * ARC_CEILING_BOW..=1e-6).contains(&mid), "the kerf law of the wire holds: {mid}");
            assert!((m.to.z - m.to.x / len).abs() < 1.1e-6, "a helix keeps its rise");
            assert_eq!((m.kind, m.feed), (MoveKind::Feed, Some(500.0)));
        }
        let bows_right = t.moves[2].to.y < 0.0;
        assert_eq!(bows_right, ccw, "a counter-clockwise arc bows to the right of travel");
    }
}

/// The same in the XZ plane, whose frame is (Z, X).
#[test]
fn a_vertical_arc_over_the_ceiling_is_chords_too() {
    let c = Point2::new(100.0, 150_000.0);
    for ccw in [true, false] {
        let mut b = PathBuilder::new(p(0.0, 7.0, 0.0));
        b.push_arc_in(MoveKind::Feed, p(200.0, 7.0, 0.0), Some(500.0), c, ccw, ArcPlane::Xz);
        let t = b.finish();
        // Seen from +Y the short way under a centre in +Z is clockwise by G18.
        if t.arc_count() == 0 {
            assert!(!ccw, "the short way only");
            assert_eq!(t.moves.len(), 82);
            assert!(t.moves[2].to.z < 0.0, "it bows away from the centre: {:?}", t.moves[2].to);
            assert!(t.moves.iter().all(|m| m.to.y == 7.0));
        } else {
            assert!(ccw);
            assert!(t.moves.iter().any(|m| move_refusal(m).is_some()), "the long way round is refused");
        }
    }
}

/// The long way round a circle of 150 m is no flat arc. It is never made
/// straight without a word.
#[test]
fn the_long_way_round_a_far_centre_stays_an_arc_and_is_refused() {
    let mut b = PathBuilder::new(p(0.0, 0.0, 0.0));
    b.push_arc(MoveKind::Feed, p(5.0, 0.0, 0.0), Some(500.0), Point2::new(2.5, -150_000.0), true);
    let t = b.finish();
    assert_eq!(t.arc_count(), 1);
    let why = move_refusal(&t.moves[0]).unwrap_or_default();
    assert_eq!(why, "the radius of the arc is 150 m, and a program can state up to 100 m");
}

#[test]
fn a_centre_that_is_no_number_is_refused_and_a_straight_move_never() {
    let m = Move::new(MoveKind::Feed, p(0.0, 0.0, 0.0), p(5.0, 0.0, 0.0), Some(500.0));
    assert_eq!(move_refusal(&m), None);
    for c in [f64::NAN, f64::INFINITY] {
        let why = move_refusal(&m.with_arc(Point2::new(c, 0.0), true)).unwrap_or_default();
        assert!(why.contains("is no number"), "{why}");
    }
}

/// The programmed moves of a compensated span post in place of the walk.
#[test]
fn an_arc_in_a_compensated_span_counts_at_the_first_move_of_the_span() {
    let feed = |a: f64, b: f64| Move::new(MoveKind::Feed, p(a, 0.0, 0.0), p(b, 0.0, 0.0), Some(500.0));
    let mut t = Toolpath::new(vec![feed(0.0, 1.0), feed(1.0, 2.0), feed(2.0, 3.0)]);
    let far = feed(1.0, 2.0).with_arc(Point2::new(1.5, 2.0e14), true);
    t.comps = vec![CompSpan { side: CompSide::Left, radius: 3.0, wear: false, first: 1, last: 2, programmed: vec![far, feed(2.0, 3.0)] }];
    let named: Vec<usize> = refused_arcs(&t).map(|(i, _)| i).collect();
    assert_eq!(named, [1]);
    t.moves[2] = feed(2.0, 3.0).with_arc(Point2::new(2.5, 2.0e14), true);
    let named: Vec<usize> = refused_arcs(&t).map(|(i, _)| i).collect();
    assert_eq!(named, [2, 1], "the walk and the span");
}
