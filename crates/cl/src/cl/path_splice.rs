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
    /// Refused, with nothing changed, where `i` is not a move of the
    /// chain, where a cycle or a compensated span reads a move after `i`
    /// (their indices would shift), or where `more` does not end where it
    /// started. A cycle spans its `first_move` up to the next cycle's, the
    /// last one up to the end of the chain: so a cycle at or before `i`
    /// that is the last one would take the new moves in, and is refused
    /// too. Returns whether the moves went in.
    pub fn splice_after(&mut self, i: usize, more: impl FnOnce(&mut PathBuilder)) -> bool {
        let Some(at_i) = self.moves.get(i) else {
            return false;
        };
        let (from, pose) = (at_i.to, at_i.axis);
        let in_cycle = self.cycles.last().is_some_and(|c| c.first_move <= i);
        let reads_tail = in_cycle || self.cycles.iter().any(|c| c.first_move > i) || self.comps.iter().any(|c| c.last > i);
        if reads_tail {
            return false;
        }
        let tail = self.moves.split_off(i + 1);
        let (at, at_pose, axis) = (self.at, self.at_pose, self.axis);
        self.at = from;
        self.at_pose = pose;
        more(self);
        if self.at != from || self.at_pose != pose {
            self.moves.truncate(i + 1);
        }
        let spliced = self.moves.len() > i + 1;
        self.moves.extend(tail);
        self.at = at;
        self.at_pose = at_pose;
        self.axis = axis;
        spliced
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::cycle::{Cycle, CycleKind};
    use super::super::super::moves::MoveKind;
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
        let turn = |b: &mut PathBuilder| {
            b.push_arc(MoveKind::Feed, Point3::new(3.0, 0.0, 0.0), Some(100.0), Point2::new(2.0, 0.0), true);
            b.push_arc(MoveKind::Feed, Point3::new(1.0, 0.0, 0.0), Some(100.0), Point2::new(2.0, 0.0), true);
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
