//! The holes of a toolpath that post as the plain moves of their chain (#4095, #9295;
//! [`crate::cl::plain_holes`] says which): no cycle record of theirs reaches a post, and the
//! dump marks the section so that a post may allow its drill the axial feed that the chain
//! makes outside a cycle.
//!
//! Provenance: our own design (a section parameter beside the existing comment parameters).

use super::cnc::{CycleRec, Record};
use crate::cl::{plain_holes, MoveKind, Toolpath};
use serde_json::json;

/// `PARAM DeepPeckChain true` when any hole of `t` posts as plain moves. What such a hole
/// would lose ([`losses`]) is a counted warning, so the program is refused by name.
pub(super) fn mark(t: &Toolpath, out: &mut Vec<Record>) {
    if !plain_holes(&t.cycles).contains(&true) {
        return;
    }
    out.push(Record::Param { name: "DeepPeckChain".into(), value: json!(true) });
    out.extend(losses(t).into_iter().map(Record::warn));
}

/// Each canned hole of `t` that the rule makes plain and that would lose something by it, by
/// name. The generator has refused it already within one copy of an operation, but the copies of
/// a pattern can put two holes on one axis that one copy does not have: the program gate asks
/// this for the joined copies, so that `verify` says what the post refuses.
#[must_use]
pub fn losses(t: &Toolpath) -> Vec<String> {
    let plain = t.cycles.iter().zip(plain_holes(&t.cycles)).filter(|(_, p)| *p);
    plain.filter_map(|(c, _)| c.lost_as_plain().map(|what| format!(
        "drilling: the hole at X{:.3} Y{:.3} to Z{:.3} stands on the axis of the hole after it, which is posted as plain moves, and plain moves lose {what} - refused: drill that hole in an operation of its own, set the dwell to 0, or clear the chip-break retract",
        c.xy.x, c.xy.y, c.bottom_z
    ))).collect()
}

/// The cycle records of `owned` that a post sees: not those of a hole that posts as plain moves.
pub(super) fn canned_cycles<'a>(t: &Toolpath, owned: &'a [CycleRec]) -> Vec<&'a CycleRec> {
    let plain: std::collections::BTreeSet<usize> = t.cycles.iter().zip(plain_holes(&t.cycles)).filter(|(_, p)| *p).map(|(c, _)| c.first_move).collect();
    owned.iter().filter(|c| !plain.contains(&c.first_move)).collect()
}

/// The records after the cycle record `records[i]` that its chain properties are read from
/// (`ChainFeedRate`, `ChainBottomZ`, `HopZ`). A hole's chain ends at the next cycle record,
/// but in a section that [`mark`] marked the next hole may be a chain hole, whose record is
/// withheld: there the chain also ends at the first cutting move outside the hole's own
/// column (the same strict test as `hop_z`), or the canned hole would be given the bottom of
/// the hole after it and a post that checks its depth against the chain would refuse the
/// section (#9295). A chain hole IN the column never follows a canned one: the rule of
/// [`plain_holes`] has withheld both records. A section with no mark is read as it always was.
pub(super) fn after<'a>(records: &'a [Record], i: usize, c: &CycleRec) -> &'a [Record] {
    let rest = records.get(i + 1..).unwrap_or_default();
    let before = records.get(..i).unwrap_or_default();
    let marked = before
        .iter()
        .rev()
        .take_while(|r| !matches!(r, Record::Section { begin: false }))
        .any(|r| matches!(r, Record::Param { name, value } if name == "DeepPeckChain" && value.as_bool() == Some(true)));
    if !marked {
        return rest;
    }
    let outside = |r: &Record| matches!(r, Record::Move(m) if m.kind != MoveKind::Rapid && ((m.x - c.x).abs() >= SAME_XY || (m.y - c.y).abs() >= SAME_XY));
    &rest[..rest.iter().position(outside).unwrap_or(rest.len())]
}

/// How close (mm) a move's XY must be to the hole to be in its column (as `fine_bore`).
const SAME_XY: f64 = 1e-6;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::{ArcPlane, CycleKind};
    use crate::post::cnc::MoveRec;

    fn cycle() -> CycleRec {
        CycleRec { kind: CycleKind::Drill, x: 5.0, y: 5.0, r_z: 1.0, bottom_z: -3.0, entry_z: 0.0, peck: 0.0, dwell: 0.0, first_move: 0, feed: Some(100.0) }
    }

    fn mv(kind: MoveKind, x: f64, z: f64) -> Record {
        Record::Move(MoveRec { kind, x, y: 5.0, z, feed: None, center: None, ccw: false, plane: ArcPlane::Xy, abc: None })
    }

    fn mark_rec(on: bool) -> Record {
        Record::Param { name: "DeepPeckChain".into(), value: json!(on) }
    }

    /// The canned hole at X5 (to Z-3), then the plain moves of a hole at X9 (to Z-12).
    fn holes() -> Vec<Record> {
        vec![
            Record::Cycle(cycle()),
            mv(MoveKind::Plunge, 5.0, -3.0),
            mv(MoveKind::Rapid, 5.0, 4.0),
            mv(MoveKind::Rapid, 9.0, 4.0),
            mv(MoveKind::Rapid, 9.0, 1.0),
            mv(MoveKind::Plunge, 9.0, -12.0),
            mv(MoveKind::Rapid, 9.0, 4.0),
        ]
    }

    fn section(mark: Option<bool>) -> Vec<Record> {
        let mut r: Vec<Record> = mark.map(mark_rec).into_iter().collect();
        r.push(Record::Section { begin: true });
        r.extend(holes());
        r.push(Record::Section { begin: false });
        r
    }

    fn chain_len(records: &[Record], from: usize) -> usize {
        let i = from + records[from..].iter().position(|r| matches!(r, Record::Cycle(_))).expect("a cycle record");
        after(records, i, &cycle()).len()
    }

    #[test]
    fn a_marked_section_ends_the_chain_before_the_next_holes_cut() {
        // The plunge, the lift and the two rapids to the next hole; not its plunge.
        assert_eq!(chain_len(&section(Some(true)), 0), 4);
    }

    #[test]
    fn a_section_with_no_mark_or_a_false_mark_is_read_to_its_end() {
        for mark in [None, Some(false)] {
            let r = section(mark);
            let i = r.iter().position(|x| matches!(x, Record::Cycle(_))).expect("cycle");
            assert_eq!(after(&r, i, &cycle()).len(), r.len() - i - 1, "{mark:?}");
        }
    }

    #[test]
    fn the_mark_of_an_earlier_section_does_not_reach_the_next_one() {
        let mut r = section(Some(true));
        let second = r.len();
        r.extend(section(None));
        let i = second + r[second..].iter().position(|x| matches!(x, Record::Cycle(_))).expect("cycle");
        assert_eq!(after(&r, i, &cycle()).len(), r.len() - i - 1);
        assert_eq!(chain_len(&r, 0), 4, "the first section is still its own");
    }

    #[test]
    fn a_cutting_move_in_the_holes_own_column_and_a_rapid_outside_it_stay_in_the_chain() {
        let mut r = vec![mark_rec(true), Record::Section { begin: true }, Record::Cycle(cycle())];
        // A fine-bore shape: cut, a lateral rapid off the axis, the rapid out, a second cut in the column.
        r.extend([mv(MoveKind::Feed, 5.0, -3.0), mv(MoveKind::Rapid, 5.2, -3.0), mv(MoveKind::Rapid, 5.2, 1.0), mv(MoveKind::Rapid, 5.0, 1.0), mv(MoveKind::Feed, 5.0, -3.0)]);
        assert_eq!(after(&r, 2, &cycle()).len(), 5);
    }

    /// The column is the hole's own XY in both axes, as narrow as the posts read it: a cut one
    /// step of the stream (0.001 mm) beside it, along X or along Y, is another hole's.
    #[test]
    fn the_column_is_the_holes_xy_in_x_and_in_y() {
        let len = |x: f64, y: f64| {
            let mut cut = mv(MoveKind::Plunge, x, -12.0);
            if let Record::Move(m) = &mut cut {
                m.y = y;
            }
            let r = [mark_rec(true), Record::Section { begin: true }, Record::Cycle(cycle()), mv(MoveKind::Plunge, 5.0, -3.0), cut];
            after(&r, 2, &cycle()).len()
        };
        for (x, y) in [(5.001, 5.0), (4.999, 5.0), (5.0, 5.001), (5.0, 4.999), (5.0, 25.0), (25.0, 5.0)] {
            assert_eq!(len(x, y), 1, "a cut at X{x} Y{y} is another hole's");
        }
        // Rounding noise of a turned frame is not a step beside the hole.
        for (x, y) in [(5.0, 5.0), (5.0 + 1e-9, 5.0), (5.0, 5.0 - 1e-9)] {
            assert_eq!(len(x, y), 2, "a cut at X{x} Y{y} is the hole's own");
        }
    }

    /// The canned hole at X5 before a chain hole on its own axis: no cycle record is left for a
    /// post, and one that would lose its dwell is a warning that names it.
    #[test]
    fn a_canned_hole_before_a_chain_hole_of_its_axis_hands_no_record_to_a_post() {
        let hole = |kind: CycleKind, y: f64, dwell: f64, at: usize, retract: Option<f64>| crate::cl::Cycle {
            kind, xy: crate::geo2d::Point2::new(5.0, y), r_z: 1.0, bottom_z: -3.0, entry_z: 0.0, peck: 0.0, dwell, first_move: at, deep: None, chip_break: crate::cl::ChipBreak { retract },
        };
        let read = |y: f64, dwell: f64| {
            let t = Toolpath { cycles: vec![hole(CycleKind::Drill, 5.0, dwell, 0, None), hole(CycleKind::Peck, y, 0.0, 4, Some(0.2))], ..Toolpath::default() };
            let owned: Vec<CycleRec> = [0, 4].map(|first_move| CycleRec { first_move, ..cycle() }).to_vec();
            let mut out = Vec::new();
            mark(&t, &mut out);
            (canned_cycles(&t, &owned).len(), out.len())
        };
        assert_eq!(read(5.0, 0.0), (0, 1), "one axis: both are plain, the mark and no warning");
        assert_eq!(read(5.0, 0.5), (0, 2), "one axis: the dwell is a warning");
        assert_eq!(read(25.0, 0.5), (1, 1), "another axis along Y: the canned hole keeps its cycle and its dwell");
    }
}
