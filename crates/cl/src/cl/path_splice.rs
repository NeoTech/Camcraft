//! Moves laid in after a move already in the chain (#8658), split from
//! `path.rs` (400-line law): a generator that learns only after a pass
//! that the tool should have done more where it stood can put that work
//! there, and the tool never flies back to it.
//!
//! Provenance: our own builder design; no outside source.

use super::PathBuilder;

impl PathBuilder {
    /// Run `more` as if the tool stood at the end of move `i`, and put
    /// what it posts between move `i` and move `i + 1` (#8658). The moves
    /// after `i` are kept as they are, so `more` must end where move `i`
    /// ends, at the same pose: then the chain still links by
    /// construction.
    ///
    /// A compensated span that lies wholly after move `i` moves on with its
    /// moves. Refused, with nothing changed, where `i` is not a move of the
    /// chain, where a compensated span runs over move `i` and past it, where
    /// a cycle reads a move after `i`, or where `more` does not end where it
    /// started. A cycle spans its `first_move` up to the next cycle's, the
    /// last one up to the end of the chain: so a cycle at or before `i`
    /// that is the last one would take the new moves in, and is refused
    /// too. Returns whether the moves went in. `more` posts moves only:
    /// a cycle or a compensated span it pushes refuses the splice, even
    /// where its moves close, and a refusal rolls back any cycle,
    /// compensated span or note it pushed, so nothing outlives the
    /// refused moves.
    pub fn splice_after(&mut self, i: usize, more: impl FnOnce(&mut PathBuilder)) -> bool {
        let Some(at_i) = self.moves.get(i) else {
            return false;
        };
        let (from, pose) = (at_i.to, at_i.axis);
        let in_cycle = self.cycles.last().is_some_and(|c| c.first_move <= i);
        let reads_tail = in_cycle || self.cycles.iter().any(|c| c.first_move > i) || self.comps.iter().any(|c| c.first <= i && c.last > i);
        if reads_tail {
            return false;
        }
        let tail = self.moves.split_off(i + 1);
        let (at, at_pose, axis) = (self.at, self.at_pose, self.axis);
        let kept = (self.cycles.len(), self.comps.len(), self.notes.len(), self.lost.len());
        self.at = from;
        self.at_pose = pose;
        more(self);
        // A cycle or a compensated span `more` pushed would read indices
        // the kept tail shifts, or span that tail: refused as a whole.
        let indexed = self.cycles.len() != kept.0 || self.comps.len() != kept.1;
        if indexed || self.at != from || self.at_pose != pose {
            self.moves.truncate(i + 1);
        }
        let spliced = self.moves.len() > i + 1;
        if !spliced {
            self.cycles.truncate(kept.0);
            self.comps.truncate(kept.1);
            self.notes.truncate(kept.2);
            self.lost.truncate(kept.3);
        }
        let new = self.moves.len() - (i + 1);
        for c in self.comps.iter_mut().filter(|c| c.first > i) {
            (c.first, c.last) = (c.first + new, c.last + new);
        }
        self.moves.extend(tail);
        self.at = at;
        self.at_pose = at_pose;
        self.axis = axis;
        spliced
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::comp::{CompSide, CompSpan};
    use super::super::super::cycle::{Cycle, CycleKind};
    use super::super::super::moves::{Move, MoveKind};
    use super::PathBuilder;
    use crate::geo2d::Point2;
    use crate::geometry::Point3;

    fn chain() -> PathBuilder {
        let mut b = PathBuilder::new(Point3::new(0.0, 0.0, 5.0));
        b.push(MoveKind::Feed, Point3::new(1.0, 0.0, 0.0), Some(100.0));
        b.push(MoveKind::Feed, Point3::new(5.0, 0.0, 0.0), Some(100.0));
        b
    }

    #[test]
    fn moves_that_end_where_they_start_go_in_after_the_move() {
        let mut b = chain();
        let went = b.splice_after(0, |b| {
            b.push_arc(MoveKind::Feed, Point3::new(3.0, 0.0, 0.0), Some(100.0), Point2::new(2.0, 0.0), true);
            b.push_arc(MoveKind::Feed, Point3::new(1.0, 0.0, 0.0), Some(100.0), Point2::new(2.0, 0.0), true);
        });
        assert!(went);
        let m = b.moves();
        assert_eq!(m.len(), 4);
        assert!(m.windows(2).all(|w| w[0].to == w[1].from), "the chain links");
        assert_eq!((m[1].from, m[2].to), (Point3::new(1.0, 0.0, 0.0), Point3::new(1.0, 0.0, 0.0)));
        assert_eq!(m[3].to, Point3::new(5.0, 0.0, 0.0));
        assert_eq!(b.at(), Point3::new(5.0, 0.0, 0.0));
    }

    #[test]
    fn moves_that_end_elsewhere_or_a_move_past_the_end_are_refused() {
        let mut b = chain();
        let before = b.moves().to_vec();
        assert!(!b.splice_after(0, |b| b.push(MoveKind::Feed, Point3::new(2.0, 1.0, 0.0), Some(100.0))));
        assert!(!b.splice_after(2, |b| b.push(MoveKind::Feed, Point3::new(9.0, 0.0, 0.0), Some(100.0))));
        assert_eq!(b.moves(), &before[..]);
        assert_eq!(b.at(), Point3::new(5.0, 0.0, 0.0));
    }

    fn turn(b: &mut PathBuilder) {
        b.push_arc(MoveKind::Feed, Point3::new(3.0, 0.0, 0.0), Some(100.0), Point2::new(2.0, 0.0), true);
        b.push_arc(MoveKind::Feed, Point3::new(1.0, 0.0, 0.0), Some(100.0), Point2::new(2.0, 0.0), true);
    }

    #[test]
    fn a_compensated_span_over_a_later_move_refuses_and_one_ending_at_the_move_does_not() {
        let feed = |a, b| Move::new(MoveKind::Feed, a, b, Some(100.0));
        let (p0, mid, p1, p2) = (Point3::new(0.0, 0.0, 5.0), Point3::new(0.5, 0.0, 2.5), Point3::new(1.0, 0.0, 0.0), Point3::new(5.0, 0.0, 0.0));
        let span = |last, programmed| CompSpan { side: CompSide::Left, radius: 3.0, wear: false, first: 0, last, programmed };
        let mut b = chain();
        b.push_comp(span(1, vec![feed(p0, p1), feed(p1, p2)]));
        assert_eq!(b.comps.len(), 1);
        let before = b.moves().to_vec();
        assert!(!b.splice_after(0, turn), "the span reads move 1, which would shift");
        assert_eq!(b.moves(), &before[..]);
        let mut b = chain();
        b.push_comp(span(0, vec![feed(p0, mid), feed(mid, p1)]));
        assert_eq!(b.comps.len(), 1);
        assert!(b.splice_after(0, turn), "the span ends at move 0, before the new moves");
        assert_eq!((b.moves().len(), b.comps[0].last), (4, 0));
    }

    #[test]
    fn a_compensated_span_after_the_move_moves_on_with_its_moves() {
        let mut b = chain();
        let programmed = vec![b.moves()[1], Move::new(MoveKind::Feed, Point3::new(5.0, 0.0, 0.0), Point3::new(9.0, 0.0, 0.0), Some(100.0))];
        b.push(MoveKind::Feed, Point3::new(9.0, 0.0, 0.0), Some(100.0));
        b.push_comp(CompSpan { side: CompSide::Left, radius: 3.0, wear: false, first: 1, last: 2, programmed });
        assert_eq!(b.comps.len(), 1);
        assert!(b.splice_after(0, turn), "the span starts after move 0");
        assert_eq!((b.comps[0].first, b.comps[0].last), (3, 4));
        assert!(b.comps[0].is_sane(b.moves()), "the span reads the moves it did");
        assert!(!b.splice_after(3, turn), "the span runs over move 3 and past it");
    }

    #[test]
    fn moves_that_end_at_another_pose_are_refused_and_leave_nothing_behind() {
        let mut b = chain();
        let before = b.moves().to_vec();
        let went = b.splice_after(0, |b| {
            b.note("said inside a refused splice");
            b.push_cycle(Cycle { kind: CycleKind::Drill, xy: Point2::new(1.0, 0.0), r_z: 2.0, bottom_z: 0.0, entry_z: 0.0, peck: 0.0, dwell: 0.0, first_move: 1, deep: None });
            b.set_axis(Some([1.0, 0.0, 1.0]));
            turn(b);
        });
        assert!(!went, "the turn closes on the point but leans the tool");
        assert_eq!(b.moves(), &before[..]);
        assert!(b.notes.is_empty() && b.cycles.is_empty(), "a refusal rolls back what `more` pushed");
        assert_eq!((b.at(), b.axis), (Point3::new(5.0, 0.0, 0.0), None));
    }

    #[test]
    fn a_cycle_pushed_by_closing_moves_refuses_the_splice() {
        let mut b = chain();
        let before = b.moves().to_vec();
        let went = b.splice_after(0, |b| {
            turn(b);
            b.push_cycle(Cycle { kind: CycleKind::Drill, xy: Point2::new(1.0, 0.0), r_z: 2.0, bottom_z: 0.0, entry_z: 0.0, peck: 0.0, dwell: 0.0, first_move: 1, deep: None });
        });
        assert!(!went, "the turn closes, but the cycle would span the kept tail");
        assert_eq!(b.moves(), &before[..]);
        assert!(b.cycles.is_empty(), "the cycle is rolled back with the moves");
    }

    #[test]
    fn an_axis_set_after_the_move_refuses_a_closing_turn_and_the_axis_is_restored() {
        let up = Some([0.0, 0.0, 1.0]);
        let mut b = chain();
        b.set_axis(up);
        let before = b.moves().to_vec();
        assert!(!b.splice_after(0, turn), "the turn would carry a pose move 0 does not hold");
        assert_eq!(b.moves(), &before[..]);
        assert!(b.splice_after(0, |b| {
            b.set_axis(None);
            turn(b);
        }));
        assert_eq!((b.moves().len(), b.axis), (4, up), "the pose said after move 0 holds again");
    }

    #[test]
    fn moves_inside_the_span_of_a_cycle_are_refused() {
        let cycle = |first_move| Cycle {
            kind: CycleKind::Drill,
            xy: Point2::new(1.0, 0.0),
            r_z: 2.0,
            bottom_z: 0.0,
            entry_z: 0.0,
            peck: 0.0,
            dwell: 0.0,
            first_move,
            deep: None,
        };
        for first_move in [0, 1] {
            let mut b = chain();
            b.push_cycle(cycle(first_move));
            let before = b.moves().to_vec();
            assert!(!b.splice_after(0, turn), "a cycle from move {first_move} spans move 0 or a later move");
            assert_eq!(b.moves(), &before[..]);
        }
    }
}
