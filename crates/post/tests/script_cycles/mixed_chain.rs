//! #9295 (pre-review of #9508): the hole boundary in a section that mixes a canned hole with
//! a hole whose chain is plain moves. The dump withholds the cycle record of a chain hole
//! (#4095 deep-hole pecking, #9295 a stated chip-break retract), so the canned hole before it
//! is followed by no `CYCLE` record: its chain properties (`ChainBottomZ`) must still end at
//! its own hole and not read the deeper moves of the next one. Before the fix the two
//! HEIDENHAIN posts refused such a section ("disagrees with the ... chain bottom").
//!
//! Each shipped mill post is run on both hole orders and on both kinds of chain hole: it
//! writes the program with no warning, the chain hole's depths stand in it in order, and the
//! canned hole's depth is written once.
//!
//! Provenance: our own audit over the shipped posts. No vendor material.
//!
//! Gate map: covers camcraft_post::post::deep_chain (after), camcraft_post::post::fine_bore
//! (chain_props), camcraft_post::post::engine, assets/posts/*.cps.

use super::deep_peck_chain::{mill, posts, read, z_words, LATHE_POSTS, NO_MILL_DRILLING};
use camcraft_post::cl::{ChipBreak, Cycle, CycleKind, DeepPeck, MoveKind, PathBuilder, Toolpath};
use camcraft_post::geo2d::Point2;
use camcraft_post::geometry::Point3;
use camcraft_post::post::{cnc, dump, engine, Dump};

const R: f64 = 1.0;
const HOP_PLANE: f64 = 5.0;
/// The canned hole: a plain Drill, 3 mm below the top.
const SHALLOW: f64 = -3.0;
/// The chain hole: deeper than the canned one.
const DEEP: f64 = -12.0;
const PECK: f64 = 2.0;
const RETRACT: f64 = 0.2;

/// Which chain hole stands beside the canned Drill.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Chain {
    /// A Peck hole with a stated chip-break retract (#9295).
    ChipBreak,
    /// A hole of the deep-hole pecking group (#4095).
    DeepGroup,
}

/// The Z positions of the chain hole after the rapid to R, with the kind of each move.
fn chain(kind: Chain) -> Vec<(MoveKind, f64)> {
    let mut zs = Vec::new();
    let mut t = R - PECK;
    loop {
        zs.push((MoveKind::Plunge, t.max(DEEP)));
        if t <= DEEP + 1e-9 {
            break;
        }
        match kind {
            Chain::ChipBreak => zs.push((MoveKind::Rapid, (t + RETRACT).min(R))),
            Chain::DeepGroup => {
                zs.push((MoveKind::Rapid, R));
                zs.push((MoveKind::Rapid, t + 1.0));
            }
        }
        t -= PECK;
    }
    zs.push((MoveKind::Rapid, R));
    zs
}

fn chain_zs(kind: Chain) -> Vec<f64> {
    chain(kind).iter().map(|(_, z)| (z * 1000.0).round() / 1000.0).collect()
}

/// Two holes in one section: the canned Drill at X10 and the chain hole at X30, in the
/// stated order.
fn program(kind: Chain, canned_first: bool) -> Toolpath {
    let mut b = PathBuilder::new(Point3::new(0.0, 10.0, HOP_PLANE));
    let canned = |b: &mut PathBuilder| {
        let at = |z: f64| Point3::new(10.0, 10.0, z);
        b.push(MoveKind::Rapid, at(HOP_PLANE), None);
        b.push(MoveKind::Rapid, at(R), None);
        let fm = b.moves_len();
        b.push(MoveKind::Plunge, at(SHALLOW), Some(100.0));
        b.push(MoveKind::Rapid, at(R), None);
        b.push_cycle(Cycle { kind: CycleKind::Drill, xy: Point2::new(10.0, 10.0), r_z: R, bottom_z: SHALLOW, entry_z: 0.0, peck: 0.0, dwell: 0.0, first_move: fm, deep: None, chip_break: ChipBreak::default() });
        b.push(MoveKind::Rapid, at(HOP_PLANE), None);
    };
    let chained = |b: &mut PathBuilder| {
        let at = |z: f64| Point3::new(30.0, 10.0, z);
        b.push(MoveKind::Rapid, at(HOP_PLANE), None);
        b.push(MoveKind::Rapid, at(R), None);
        let fm = b.moves_len();
        for (k, z) in chain(kind) {
            b.push(k, at(z), (k != MoveKind::Rapid).then_some(100.0));
        }
        let deep = DeepPeck { decrement: 0.0, min_peck: 0.0, chip_break_depth: 0.0, chip_break_retract: 0.0, advance_stop: 1.0, start_depth: 0.0, preposition_feed: None };
        let (cycle, deep, chip_break) = match kind {
            Chain::ChipBreak => (CycleKind::Peck, None, ChipBreak { retract: Some(RETRACT) }),
            Chain::DeepGroup => (CycleKind::Deep, Some(deep), ChipBreak::default()),
        };
        b.push_cycle(Cycle { kind: cycle, xy: Point2::new(30.0, 10.0), r_z: R, bottom_z: DEEP, entry_z: 0.0, peck: PECK, dwell: 0.0, first_move: fm, deep, chip_break });
        b.push(MoveKind::Rapid, at(HOP_PLANE), None);
    };
    if canned_first {
        canned(&mut b);
        chained(&mut b);
    } else {
        chained(&mut b);
        canned(&mut b);
    }
    b.finish()
}

fn stream(kind: Chain, canned_first: bool) -> String {
    let d = Dump {
        op_name: "Mixed",
        tool_number: 4,
        tool_name: "DRILL 6",
        tool_kind: "drill",
        tool_diameter: 6.0,
        rpm: 2400.0,
        clearance_z: HOP_PLANE,
        retract_z: HOP_PLANE,
        top_z: 0.0,
        stock: [-50.0, 50.0, -50.0, 50.0],
        stock_top_z: 0.0,
        stock_bottom_z: Some(-30.0),
        ..Dump::default()
    };
    cnc::serialize(&dump(&program(kind, canned_first), &d))
}

fn mill_posts() -> Vec<String> {
    posts().into_iter().filter(|s| !NO_MILL_DRILLING.contains(&s.as_str()) && !LATHE_POSTS.contains(&s.as_str())).collect()
}

fn holds_run(zs: &[f64], want: &[f64]) -> bool {
    zs.windows(want.len()).any(|w| w.iter().zip(want).all(|(z, v)| (z - v).abs() < 6e-4))
}

/// Every mill post writes the mixed section in both hole orders: no refusal, no warning,
/// the chain hole's moves exact and in order, and the canned hole's depth not lost.
#[test]
fn every_mill_post_writes_a_canned_hole_beside_a_chain_hole_in_both_orders() {
    let mut ran = 0;
    for kind in [Chain::ChipBreak, Chain::DeepGroup] {
        for canned_first in [true, false] {
            let text = stream(kind, canned_first);
            assert_eq!(text.matches("\nCYCLE ").count(), 1, "one cycle record, the canned hole's:\n{text}");
            assert!(text.contains("CYCLE DRILL") && text.contains("PARAM DeepPeckChain true"), "{text}");
            let want = chain_zs(kind);
            for stem in mill_posts() {
                let tag = format!("{stem}, {kind:?}, canned hole {}", if canned_first { "first" } else { "last" });
                let out = engine::run(&read(&format!("assets/posts/{stem}.cps")), &mill(&stem), &text).unwrap_or_else(|e| panic!("{tag}: refused: {e}"));
                assert!(out.warnings.is_empty(), "{tag}: {:?}\n{}", out.warnings, out.program);
                let zs = z_words(&out.program);
                assert!(holds_run(&zs, &want), "{tag}: the program does not make the chain {want:?}; its Z words: {zs:?}\n{}", out.program);
                // The canned hole is drilled to its own depth: as a Z word, or as the depth
                // word of a HEIDENHAIN cycle 200 (Q201, measured from the hole's entry).
                let own = zs.iter().any(|z| (z - SHALLOW).abs() < 6e-4) || out.program.contains("Q201=-3") || out.program.contains("Q201=-3.");
                assert!(own, "{tag}: the canned hole's depth {SHALLOW} is not in the program:\n{}", out.program);
                ran += 1;
            }
        }
    }
    assert!(ran >= 4 * 17, "{ran} programs");
}

/// The chain bottom a script reads for the canned hole is its own, whatever follows it.
#[test]
fn the_heidenhain_posts_write_cycle_200_for_the_canned_hole_and_blocks_for_the_chain() {
    for stem in ["heidenhain", "heidenhain-klartext"] {
        for kind in [Chain::ChipBreak, Chain::DeepGroup] {
            let out = engine::run(&read(&format!("assets/posts/{stem}.cps")), &mill(stem), &stream(kind, true)).unwrap_or_else(|e| panic!("{stem} {kind:?}: {e}"));
            assert!(out.warnings.is_empty(), "{stem} {kind:?}: {:?}", out.warnings);
            assert_eq!(out.program.matches("Q201=").count(), 1, "{stem} {kind:?}: one cycle 200, for the canned hole:\n{}", out.program);
            let deep_blocks = z_words(&out.program).iter().filter(|z| (**z - DEEP).abs() < 6e-4).count();
            assert_eq!(deep_blocks, 1, "{stem} {kind:?}: the chain hole reaches its bottom once:\n{}", out.program);
        }
    }
}
