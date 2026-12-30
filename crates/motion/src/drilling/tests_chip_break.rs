//! #9295: the Peck cycle's stated chip-break retract - each law of
//! [`super::chip_break`] - and the refusals by name.
//!
//! Provenance: our own fixtures and laws. No vendor material.

use super::tests::{drill_tool, hole, params};
use super::*;
use crate::cl::{ChipBreak, CycleKind, MoveKind, Toolpath};
use crate::units::Unit;

const R: f64 = 10.0;

/// One 6 mm hole from Z 10 down to `floor`, cycle `cycle`, peck `peck`, retract `retract`.
fn run(cycle: CycleChoice, peck: f64, retract: Option<f64>, floor: f64, unit: Unit) -> Result<Toolpath, String> {
    let tool = drill_tool(6.0);
    let hs = [hole((10.0, 10.0), 3.0, 10.0, floor, false)];
    let mut p = params(&tool, &hs);
    (p.cycle, p.peck, p.chip_break) = (cycle, peck, ChipBreak { retract });
    drill_in(&p, unit).map_err(|e| e.to_string())
}

fn peck(peck: f64, retract: Option<f64>, floor: f64) -> Toolpath {
    run(CycleChoice::Peck, peck, retract, floor, Unit::Millimeters).expect("a chain")
}

/// `(depth the peck reached, where the hop after it ended)` for each chip break of the one hole.
fn hops(t: &Toolpath) -> Vec<(f64, f64)> {
    let c = &t.cycles[0];
    let m = &t.moves[c.first_move..];
    m.windows(2)
        .filter(|w| w[0].kind == MoveKind::Plunge && w[1].kind == MoveKind::Rapid && w[0].to.z > c.bottom_z + 1e-9)
        .map(|w| (w[0].to.z, w[1].to.z))
        .collect()
}

#[test]
fn a_stated_retract_is_the_hop_of_every_chip_break() {
    // The issue's numbers: peck 0.3 mm, chip-break retract 0.2 mm.
    let t = peck(0.3, Some(0.2), 2.0);
    let h = hops(&t);
    assert_eq!(h.len(), 26, "8 mm in 0.3 mm pecks: 27 pecks, 26 chip breaks");
    for (i, (at, up)) in h.iter().enumerate() {
        assert!((at - (R - 0.3 * (i + 1) as f64)).abs() < 1e-9, "peck {i} reaches {at}");
        assert!((up - at - 0.2).abs() < 1e-9, "hop {i}: {at} -> {up}, not 0.2 mm");
    }
    let c = &t.cycles[0];
    assert_eq!((c.kind, c.peck, c.chip_break), (CycleKind::Peck, 0.3, ChipBreak { retract: Some(0.2) }));
    assert_eq!(t.moves[c.first_move..].iter().rfind(|m| m.kind == MoveKind::Plunge).map(|m| m.to.z), Some(2.0));
}

/// The moves of a path with a stated retract without the two rapids that law 5 adds after the first.
fn without_the_opening(t: &Toolpath) -> Vec<crate::cl::Move> {
    [&t.moves[..1], &t.moves[3..]].concat()
}

#[test]
fn none_stated_keeps_the_chain_that_main_made_and_a_stated_millimetre_is_the_same_chain() {
    let old = peck(2.0, None, 2.0);
    assert_eq!(hops(&old), vec![(8.0, 9.0), (6.0, 7.0), (4.0, 5.0)], "the 1 mm hop");
    assert_eq!(old.cycles[0].chip_break, ChipBreak::default(), "none stated: the canned cycle");
    let stated = peck(2.0, Some(CHIP_BREAK), 2.0);
    assert_eq!(without_the_opening(&stated), old.moves, "the same moves");
    assert!(stated.cycles[0].chip_break.stated(), "stated: plain moves at the post");
}

#[test]
fn a_hop_never_ends_above_the_r_plane_nor_at_or_below_the_depth_it_left() {
    // A retract longer than the first pecks: the early hops stop at R.
    let t = peck(0.5, Some(1.2), 2.0);
    let h = hops(&t);
    assert_eq!(&h[..3], &[(9.5, 10.0), (9.0, 10.0), (8.5, 9.7)], "{h:?}");
    // A seeded sweep of pecks, retracts and depths: the law of the hop holds for each.
    let mut s = 0x9295_u64;
    let mut next = || {
        s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (s >> 33) as f64 / (1u64 << 31) as f64
    };
    for _ in 0..600 {
        let (step, hop, floor) = (0.05 + (next() * 80.0).round() * 0.05, 0.005 + (next() * 400.0).round() * 0.005, (next() * 9.0 * 20.0).round() / 20.0);
        if hop >= R - floor {
            let why = run(CycleChoice::Peck, step, Some(hop), floor, Unit::Millimeters).expect_err("too long");
            assert!(why.contains("is not less than the travel"), "{why}");
            continue;
        }
        let t = peck(step, Some(hop), floor);
        let c = &t.cycles[0];
        assert!((c.bottom_z - floor).abs() < 1e-9);
        for (at, up) in hops(&t) {
            assert!(up <= R + 1e-9 && up > at, "peck {step} hop {hop} floor {floor}: {at} -> {up}");
            assert!((up - (at + hop).min(R)).abs() < 2e-3 + 1e-9, "peck {step} hop {hop}: {at} -> {up}");
        }
        assert!(t.moves[c.first_move..].iter().filter(|m| m.kind == MoveKind::Plunge).all(|m| m.to.z <= R + 1e-9 && m.to.z >= floor - 1e-9), "inside R..bottom");
        let plunges = |t: &Toolpath| t.moves.iter().filter(|m| m.kind == MoveKind::Plunge).map(|m| m.to.z).collect::<Vec<_>>();
        assert_eq!(plunges(&t), plunges(&peck(step, None, floor)), "the retract changes no peck depth");
    }
}

#[test]
fn a_retract_that_makes_no_chain_is_refused_by_name() {
    let bad = |retract: f64, unit: Unit| run(CycleChoice::Peck, 0.3, Some(retract), 2.0, unit).expect_err("refused");
    assert!(bad(0.0, Unit::Millimeters).contains("chip-break retract 0.000 mm must be above zero"));
    assert!(bad(-0.2, Unit::Millimeters).contains("must be above zero"));
    assert!(bad(f64::NAN, Unit::Millimeters).contains("finite number"));
    assert!(bad(0.0005, Unit::Millimeters).contains("under the posted resolution 0.001 mm"));
    assert!(bad(0.002, Unit::Inches).contains("under the posted resolution 0.00010 in"));
    let long = bad(8.0, Unit::Millimeters);
    assert!(long.contains("hole 1: chip-break retract 8.000 mm is not less than the travel from the R plane to the hole bottom (8.000 mm)"), "{long}");
    assert!(bad(25.4, Unit::Inches).contains("chip-break retract 1.00000 in"), "{}", bad(25.4, Unit::Inches));
    for cycle in [CycleChoice::Drill, CycleChoice::Deep, CycleChoice::Spot, CycleChoice::Bore] {
        let why = run(cycle, 0.3, Some(0.2), 2.0, Unit::Millimeters).expect_err("another cycle");
        assert!(why.contains("a chip-break retract needs cycle Peck or Auto"), "{cycle:?}: {why}");
    }
}

#[test]
fn auto_uses_the_stated_retract_on_the_holes_it_pecks_and_on_no_other() {
    // 6 mm drill: 8 mm deep is a peck (up to four diameters), 4 mm deep a plain drill.
    let pecked = run(CycleChoice::Auto, 1.5, Some(0.4), 2.0, Unit::Millimeters).expect("auto");
    assert_eq!((pecked.cycles[0].kind, pecked.cycles[0].chip_break.retract), (CycleKind::Peck, Some(0.4)));
    assert!(hops(&pecked).iter().all(|(at, up)| (up - at - 0.4).abs() < 1e-9), "{:?}", hops(&pecked));
    let plain = run(CycleChoice::Auto, 1.5, Some(0.4), 6.0, Unit::Millimeters).expect("auto");
    assert_eq!((plain.cycles[0].kind, plain.cycles[0].chip_break), (CycleKind::Drill, ChipBreak::default()));
    assert_eq!(without_the_opening(&plain), run(CycleChoice::Auto, 1.5, None, 6.0, Unit::Millimeters).expect("auto").moves);
}

/// Two holes on one axis (law 4): the shallow Drill hole right before the pecked one is posted as
/// plain moves, which make no dwell. A stated dwell is refused by name at that hole, and each way
/// round that the message names makes a path.
#[test]
fn a_dwell_of_a_hole_that_is_posted_as_plain_moves_is_refused_by_name_with_a_way_round() {
    let tool = drill_tool(6.0);
    let run = |list: &[(f64, f64, f64)], dwell: f64, retract: Option<f64>| {
        let hs: Vec<_> = list.iter().map(|&(x, y, floor)| hole((x, y), 3.0, 10.0, floor, false)).collect();
        let mut p = params(&tool, &hs);
        (p.cycle, p.peck, p.dwell, p.chip_break) = (CycleChoice::Auto, 2.0, dwell, ChipBreak { retract });
        drill_in(&p, Unit::Millimeters)
    };
    let (shallow, deep) = ((10.0, 10.0, 6.0), (10.0, 10.0, -4.0));
    let why = run(&[shallow, deep], 0.5, Some(0.2)).expect_err("the dwell would be lost");
    assert!(matches!(&why, crate::machining2d::GenError::At { at, .. } if (at.x, at.y, at.z) == (10.0, 10.0, 10.0)), "at the hole's mouth: {why:?}");
    let why = why.to_string();
    for words in ["hole 1: it stands on the axis of hole 2", "would lose its dwell at the bottom", "set the dwell to 0", "clear the chip-break retract", "drill hole 1 in an operation of its own"] {
        assert!(why.contains(words), "{words}: {why}");
    }
    // Each hole is asked, not the first plain one alone: a pecked hole before the pair loses nothing.
    let why = run(&[(30.0, 10.0, -4.0), shallow, deep], 0.5, Some(0.2)).expect_err("the dwell of hole 2").to_string();
    assert!(why.contains("hole 2: it stands on the axis of hole 3"), "{why}");
    // The ways round, and the jobs that need none.
    let ok = |list: &[(f64, f64, f64)], dwell: f64, retract: Option<f64>| run(list, dwell, retract).map(|t| t.cycles.iter().map(|c| (c.kind, c.dwell)).collect::<Vec<_>>()).expect("a path");
    assert_eq!(ok(&[shallow, deep], 0.0, Some(0.2)), [(CycleKind::Drill, 0.0), (CycleKind::Peck, 0.0)], "no dwell");
    assert_eq!(ok(&[shallow, deep], 0.5, None), [(CycleKind::Drill, 0.5), (CycleKind::Peck, 0.0)], "no retract");
    assert_eq!(ok(&[shallow], 0.5, Some(0.2)), [(CycleKind::Drill, 0.5)], "an operation of its own");
    assert_eq!(ok(&[deep, shallow], 0.5, Some(0.2)), [(CycleKind::Peck, 0.0), (CycleKind::Drill, 0.5)], "after the pecked hole it keeps its cycle");
    assert_eq!(ok(&[shallow, (10.0, 30.0, -4.0)], 0.5, Some(0.2)), [(CycleKind::Drill, 0.5), (CycleKind::Peck, 0.0)], "another axis along Y");
    assert_eq!(ok(&[shallow, (30.0, 10.0, -4.0)], 0.5, Some(0.2)), [(CycleKind::Drill, 0.5), (CycleKind::Peck, 0.0)], "another axis along X");
}

/// Law 5: a path with a stated retract opens with three rapids over its first hole, to R, over R
/// and to R, whatever the clearance plane and whatever the first hole is posted as.
#[test]
fn a_path_with_a_stated_retract_opens_with_three_rapids_over_its_first_hole() {
    let tool = drill_tool(6.0);
    let group = crate::cl::DeepPeck { decrement: 0.0, min_peck: 1.0, chip_break_depth: 1.0, chip_break_retract: 0.2, advance_stop: 0.5, start_depth: 0.0, preposition_feed: None };
    let run = |list: &[(f64, f64)], clearance: f64, retract: Option<f64>, deep: bool| {
        let hs: Vec<_> = list.iter().map(|&(x, floor)| hole((x, 20.0), 3.0, 10.0, floor, false)).collect();
        let mut p = params(&tool, &hs);
        (p.cycle, p.peck, p.clearance_z, p.chip_break) = (if deep { CycleChoice::Deep } else { CycleChoice::Auto }, 2.0, clearance, ChipBreak { retract });
        p.deep = deep.then_some(group);
        drill_in(&p, Unit::Millimeters).expect("a path")
    };
    // Auto on a 6 mm drill: 4 mm deep is the Drill, 8 mm the Peck, 30 mm the Deep cycle.
    let (shallow, pecked, deepest) = (6.0, 2.0, -20.0);
    let lists: [&[(f64, f64)]; 7] = [
        &[(10.0, pecked)],
        &[(10.0, shallow), (10.0, pecked)],
        &[(10.0, pecked), (10.0, shallow)],
        // The first hole keeps its canned cycle: before a pecked hole of another axis, and alone.
        &[(10.0, shallow), (40.0, pecked)],
        &[(10.0, deepest), (40.0, pecked)],
        &[(10.0, shallow)],
        &[(10.0, deepest), (40.0, shallow)],
    ];
    // The clearance plane, where the path starts, and the height over R: the clearance plane from 1 mm on.
    for (clearance, top, over) in [(25.0, 25.0, 25.0), (R + 1.0, R + 1.0, R + 1.0), (R + 0.999, R + 0.999, R + 1.0), (R + 0.001, R + 0.001, R + 1.0), (R, R, R + 1.0), (R - 3.0, R, R + 1.0)] {
        for list in lists {
            let t = run(list, clearance, Some(0.2), false);
            let open: Vec<_> = t.moves.iter().take_while(|m| m.kind == MoveKind::Rapid).map(|m| (m.from.z, m.to.z)).collect();
            assert_eq!(open, [(top, R), (R, over), (over, R)], "{list:?}, clearance {clearance}");
            assert!(t.moves[..3].iter().all(|m| [m.from.x, m.from.y, m.to.x, m.to.y] == [10.0, 20.0, 10.0, 20.0] && m.feed.is_none()));
            assert!(t.cycles[0].first_move == 3 && t.is_chained());
            // The rapids are all that the law adds.
            let plain = run(list, clearance, None, false);
            let cuts = |t: &Toolpath| t.moves.iter().filter(|m| m.kind != MoveKind::Rapid).map(|m| m.to.z).collect::<Vec<_>>();
            assert_eq!(cuts(&t), cuts(&plain));
            for (a, b) in t.cycles.iter().zip(&plain.cycles) {
                assert_eq!(t.moves[a.first_move].to, plain.moves[b.first_move].to, "each record stands at its own chain");
            }
            let own = usize::from(clearance > R);
            assert_eq!((plain.cycles[0].first_move, &plain.moves[..own]), (own, &t.moves[..own]), "none stated: the path of main, whose approach stands first");
        }
        // `main`'s deep-hole pecking group (#9651) states no retract of this kind.
        let group = run(&[(10.0, deepest)], clearance, None, true);
        assert_eq!(group.cycles[0].first_move, usize::from(clearance > R), "clearance {clearance}");
    }
}

/// Law 5 on a machine: the height over R is what fits under the top of the Z travel. With less
/// than ten posted steps left the operation is refused by name, in the document's unit.
#[test]
fn the_rapid_over_r_stays_under_the_top_of_the_z_travel() {
    let tool = drill_tool(6.0);
    let hs = [hole((10.0, 20.0), 3.0, 10.0, 0.0, false)];
    let run = |clearance: f64, ceiling: f64, unit: Unit, retract: Option<f64>| {
        let mut p = params(&tool, &hs);
        (p.cycle, p.peck, p.clearance_z, p.chip_break) = (CycleChoice::Peck, 2.0, clearance, ChipBreak { retract });
        super::drill_under(ZRoom { top: Some(ceiling), ..ZRoom::default() }, &p, unit).map(|t| t.moves[1].to.z - R).map_err(|e| e.to_string())
    };
    let (mm, inch) = (Unit::Millimeters, Unit::Inches);
    for (clearance, left, unit, over) in [(R, 9.0, mm, 1.0), (R, 0.4, mm, 0.4), (R, 0.01, mm, 0.01), (R, 0.0254, inch, 0.0254), (R + 0.5, 0.7, mm, 0.7), (R + 5.0, 5.0, mm, 5.0)] {
        let got = run(clearance, R + left, unit, Some(0.2)).unwrap_or_else(|e| panic!("{left} mm left: {e}"));
        assert!(got <= left && (got - over).abs() < 2e-6, "{left} mm left, clearance {clearance}: {got}");
    }
    // A clearance plane over the travel is `main`'s own refusal, at the machine check: nothing moves here.
    assert!(run(R + 5.0, R + 2.0, mm, Some(0.2)).is_ok_and(|z| z == 5.0) && run(R + 0.5, R + 0.2, mm, Some(0.2)).is_ok_and(|z| z == 0.5));
    for (left, unit, least, says) in [(0.009, mm, "0.010 mm", "0.009 mm"), (0.0099, mm, "0.010 mm", "0.009 mm"), (0.0, mm, "0.010 mm", "0.000 mm"), (-3.0, mm, "0.010 mm", "0.000 mm"), (0.0253, inch, "0.00100 in", "0.00099 in")] {
        let why = run(R, R + left, unit, Some(0.2)).unwrap_err();
        assert!(why.contains(&format!("at least {least} over the R plane")) && why.contains(&format!("ends {says} over it")) && why.contains("clear the chip-break retract"), "{why}");
        assert!(run(R, R + left, unit, None).is_ok(), "none stated: the path of main");
    }
    // The length of the slide counts from the lowest point of the path, here Z0, 10 mm under R.
    let slide = |length: f64, others: Option<f64>, top: Option<f64>| {
        let mut p = params(&tool, &hs);
        (p.cycle, p.peck, p.clearance_z, p.chip_break) = (CycleChoice::Peck, 2.0, R, ChipBreak { retract: Some(0.2) });
        super::drill_under(ZRoom { top, slide: Some(length), others }, &p, mm).map(|t| t.moves[1].to.z - R).map_err(|e| e.to_string())
    };
    // What the other operations leave on it counts the same. Neither refuses: where less than
    // 0.01 mm is left the slide sets no limit here, and the machine check judges the program.
    for (length, others, top, over) in [
        (50.0, None, None, 1.0),
        (10.4, None, None, 0.4),
        (10.4, None, Some(R + 0.3), 0.3),
        (10.2, None, Some(R + 0.3), 0.2),
        (50.0, Some(R + 0.4), None, 0.4),
        (10.2, Some(R + 0.4), None, 0.2),
        (10.0, None, None, 1.0),
        (10.009, None, None, 1.0),
        (9.0, None, Some(R + 0.3), 0.3),
        (50.0, Some(R - 5.5), None, 1.0),
        (50.0, Some(R + 0.009), Some(R + 0.3), 0.3),
    ] {
        let got = slide(length, others, top);
        assert!(got.as_ref().is_ok_and(|z| (z - over).abs() < 2e-6 && *z <= over), "a slide of {length} mm, the others leave {others:?}, travel to {top:?}: {got:?}");
    }
    assert!(slide(50.0, None, Some(R)).is_err_and(|why| why.contains("ends 0.000 mm over it")), "the travel refuses");
}
