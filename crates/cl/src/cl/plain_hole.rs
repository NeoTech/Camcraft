//! Which holes of a path are posted as the plain moves of their chain, with no
//! canned cycle (#4095, #9295). One rule, asked by the post dump (whose cycle
//! record it withholds), by the generator (which refuses what would be lost)
//! and by the time estimate.
//!
//! Provenance: our own rule. That a control runs a canned hole from its cycle
//! block alone (RS-274 G81 to G89) is why a post writes none of that hole's own
//! moves; the rule keeps the next hole out of what is not written.
//!
//! The rule:
//! 1. A hole whose chain no canned cycle makes is plain: the deep-hole pecking
//!    group, or a Peck cycle with a stated chip-break retract.
//! 2. A canned hole is plain too when the hole after it is plain and stands in
//!    the same column. A post that has written a canned cycle writes no move of
//!    that hole's column at or below R (the control makes them). The cycle
//!    record of the next hole ends that; a plain hole has no record, so with the
//!    retract plane at R nothing would tell the post that a new hole starts, and
//!    the whole hole would be missing from the program with no message.
//! 3. Rule 2 is read from the last hole back, so a run of canned holes on one
//!    axis before a plain one is plain as a whole.
//!
//! A canned hole AFTER a plain one keeps its cycle: its own record starts it.

use super::cycle::{Cycle, CycleKind};

/// Two holes nearer than this (mm), in X and in Y, stand in one column. The
/// posted stream holds whole micrometres ([`super::text::TEXT_SCALE`]): two
/// holes less than one step apart (the fit noise of two coaxial eyes) can read
/// as one XY there, and in a turned frame a little more can. Too wide costs
/// nothing, a hole is then posted as the moves that its path shows; too narrow
/// loses a hole.
pub const SAME_COLUMN: f64 = 2.0 * super::text::TEXT_SCALE;

impl Cycle {
    /// Rule 1: no canned cycle makes this hole's chain. The program cannot state
    /// the numbers of the deep-hole pecking group (#4095) nor the back-off of a
    /// control's chip-break cycle (#9295: a parameter of the machine, or fixed).
    #[must_use]
    pub fn chain_only(&self) -> bool {
        self.deep.is_some() || self.chip_break.stated()
    }

    fn same_column(&self, other: &Cycle) -> bool {
        (self.xy.x - other.xy.x).abs() < SAME_COLUMN && (self.xy.y - other.xy.y).abs() < SAME_COLUMN
    }

    /// What this canned hole would lose as plain moves, or `None`. Its moves do
    /// all that a Spot, a Drill and a Deep cycle do but the dwell (a Deep hole
    /// feeds down from R at each peck, where the control goes back at rapid: more
    /// time, the same cut). No document puts a hole of another cycle before a
    /// plain one; a stream that does is refused, because most of those cycles do
    /// more than their moves say (a thread's spindle sync, a spindle stop, an
    /// oriented shift, the control's own chip-break back-off).
    #[must_use]
    pub fn lost_as_plain(&self) -> Option<&'static str> {
        if self.chain_only() {
            return None;
        }
        if !matches!(self.kind, CycleKind::Spot | CycleKind::Drill | CycleKind::Deep) {
            return Some("what its cycle does beyond its moves");
        }
        (self.dwell > 0.0).then_some("its dwell at the bottom")
    }
}

/// For each cycle of `cycles` whether its hole is posted as plain moves.
#[must_use]
pub fn plain_holes(cycles: &[Cycle]) -> Vec<bool> {
    let mut plain: Vec<bool> = cycles.iter().map(Cycle::chain_only).collect();
    if !plain.contains(&true) {
        return plain;
    }
    // Program order, as the post dump puts the records.
    let mut order: Vec<usize> = (0..cycles.len()).collect();
    order.sort_by_key(|&i| cycles[i].first_move);
    for pair in order.windows(2).rev() {
        let (hole, next) = (pair[0], pair[1]);
        if plain[next] && cycles[hole].same_column(&cycles[next]) {
            plain[hole] = true;
        }
    }
    plain
}

#[cfg(test)]
mod tests {
    use super::super::chip_break::ChipBreak;
    use super::*;
    use crate::geo2d::Point2;

    fn hole(kind: CycleKind, x: f64, y: f64, at: usize) -> Cycle {
        Cycle { kind, xy: Point2::new(x, y), r_z: 1.0, bottom_z: -5.0, entry_z: 0.0, peck: 0.0, dwell: 0.0, first_move: at, deep: None, chip_break: ChipBreak::default() }
    }

    /// A row of holes on the axis X0 Y0: `P` states a retract, every other letter is canned.
    fn row(spec: &str) -> Vec<Cycle> {
        spec.chars()
            .enumerate()
            .map(|(i, c)| match c {
                'P' => Cycle { chip_break: ChipBreak { retract: Some(0.2) }, ..hole(CycleKind::Peck, 0.0, 0.0, 3 * i) },
                'G' => hole(CycleKind::Deep, 0.0, 0.0, 3 * i),
                _ => hole(CycleKind::Drill, 0.0, 0.0, 3 * i),
            })
            .collect()
    }

    fn shown(cycles: &[Cycle]) -> String {
        plain_holes(cycles).iter().map(|p| if *p { 'p' } else { 'c' }).collect()
    }

    #[test]
    fn a_canned_hole_is_plain_only_before_a_plain_hole_of_its_column() {
        for (spec, want) in [("", ""), ("D", "c"), ("DGD", "ccc"), ("P", "p"), ("DP", "pp"), ("GP", "pp"), ("PD", "pc"), ("DDP", "ppp"), ("DPD", "ppc"), ("PDP", "ppp"), ("PDD", "pcc"), ("PDDPG", "ppppc")] {
            assert_eq!(shown(&row(spec)), want, "{spec}");
        }
    }

    #[test]
    fn the_order_is_the_programs_and_not_the_lists() {
        let mut c = row("DP");
        (c[0].first_move, c[1].first_move) = (9, 0);
        assert_eq!(shown(&c), "cp", "the canned hole is drilled after the plain one");
        let mut c = row("PD");
        (c[0].first_move, c[1].first_move) = (9, 0);
        assert_eq!(shown(&c), "pp", "the canned hole is drilled before the plain one");
    }

    /// Under one step of the stream apart (either axis, either sign) is one column; two steps
    /// apart is another one. Another hole between the two ends the run.
    #[test]
    fn the_column_is_two_steps_of_the_stream_wide_in_x_and_in_y() {
        let mut c = row("DP");
        for d in [0.0004, -0.0004, 0.0019, -0.0019] {
            for (x, y) in [(d, 0.0), (0.0, d), (d, d)] {
                c[0].xy = Point2::new(x, y);
                assert_eq!(shown(&c), "pp", "{x} {y}");
            }
        }
        for d in [0.0021, -0.0021, 0.01, 20.0] {
            for (x, y) in [(d, 0.0), (0.0, d), (d, d)] {
                c[0].xy = Point2::new(x, y);
                assert_eq!(shown(&c), "cp", "{x} {y}");
            }
        }
        let mut c = row("DDP");
        c[1].xy = Point2::new(8.0, 0.0);
        assert_eq!(shown(&c), "ccp", "the hole between them ends the first one's cycle");
    }

    #[test]
    fn a_dwell_and_the_action_of_another_cycle_are_what_plain_moves_lose() {
        for kind in [CycleKind::Spot, CycleKind::Drill, CycleKind::Deep] {
            let mut c = hole(kind, 0.0, 0.0, 0);
            assert_eq!(c.lost_as_plain(), None, "{kind:?}");
            c.dwell = 0.5;
            assert_eq!(c.lost_as_plain(), Some("its dwell at the bottom"), "{kind:?}");
        }
        for kind in [CycleKind::Peck, CycleKind::Tap, CycleKind::FloatingTap, CycleKind::Bore, CycleKind::BackBore, CycleKind::Ream, CycleKind::FineBore] {
            assert!(hole(kind, 0.0, 0.0, 0).lost_as_plain().is_some_and(|w| w.contains("beyond its moves")), "{kind:?}");
        }
        assert_eq!(row("P")[0].lost_as_plain(), None, "a stated retract is posted as the moves it is");
    }
}
