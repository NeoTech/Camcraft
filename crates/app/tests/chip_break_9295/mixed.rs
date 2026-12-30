//! #9295 (pre-review of #9508): one Drill operation whose cycle Auto gives its holes different
//! cycles - a shallow hole the plain Drill, a deeper one the Peck cycle, the deepest the
//! full-retract Deep cycle - with a stated chip-break retract. Only the Peck holes read the
//! retract and are posted as plain moves; the canned holes beside them keep their cycle
//! records. Before the hole-boundary fix (`camcraft_post::post::deep_chain::after`) the two
//! HEIDENHAIN posts refused such a job when a canned hole stood before a Peck hole, although
//! they post the same job with no retract stated.
//!
//! Every shipped post is run on every order of the holes: a post that writes the job with no
//! retract stated writes it with one, with no G73, and each Peck hole's chain stands in the
//! program move for move, each hop the stated one.
//!
//! Provenance: our own fixtures (common::solid_part). No vendor material.

use super::common::solid_part::{circle, plate_cell, rect, walls};
use super::grid::{params, post, posts, world_on, Job};
use super::hole_reader::each_hole_is_cut;
use super::holes_of;
use camcraft_app::cl::{ChipBreak, CycleKind, MoveKind, Toolpath};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::model;
use camcraft_app::operation::{OpParams, OpStatus};
use flecs_ecs::prelude::World;

const THICK: f64 = 40.0;
const R_OVER: f64 = 2.0;
const DIA: f64 = 6.0;
const PECK: f64 = 2.0;
const RETRACT: f64 = 0.2;
/// The width of the cell of one hole.
const CELL: f64 = 20.0;
/// Depths below the top that Auto gives, to a 6 mm drill, the Drill, Peck and Deep cycle.
const DRILL: f64 = 4.0;
const PECKED: f64 = 15.0;
const DEEP: f64 = 30.0;
/// A long-series drill: the catalog's 6 mm jobber (18 mm of flute) does not reach the Deep hole.
const FLUTE: f64 = 45.0;

fn job() -> Job {
    Job { tool: "DR-0600", dia: DIA, thick: THICK, r_over: R_OVER, bottom: 0.0, cycle: CycleChoice::Auto, peck: PECK, inch: false }
}

fn x_of(i: usize, n: usize) -> f64 {
    (i as f64 + 0.5 - n as f64 / 2.0) * CELL
}

/// The document: a plate with one blind hole for each depth, in a row, and the Auto operation
/// over them in that order.
fn world(depths: &[f64], retract: Option<f64>, picomax: bool) -> World {
    let n = depths.len();
    let half = n as f64 * CELL / 2.0;
    // The outer wall carries the cell corners, so the cells' caps meet it vertex to vertex.
    let mut outer: Vec<(f64, f64)> = (0..=n).map(|i| (-half + i as f64 * CELL, -30.0)).collect();
    outer.extend((0..=n).rev().map(|i| (-half + i as f64 * CELL, 30.0)));
    let mut f = Vec::new();
    walls(&outer, 0.0, THICK, true, &mut f);
    for (i, d) in depths.iter().enumerate() {
        let x = x_of(i, n);
        plate_cell(&rect(x - CELL / 2.0, -30.0, x + CELL / 2.0, 30.0), Some((&circle((x, 0.0), DIA / 2.0 + 1.0, 48), THICK - d)), 0.0, THICK, &mut f);
    }
    let j = job();
    let mut p = params(&j);
    if let OpParams::Drill { bottom_z, holes, chip_break, .. } = &mut p {
        *bottom_z = None;
        *holes = depths.iter().enumerate().map(|(i, d)| Hole { xy: Point2::new(x_of(i, n), 0.0), radius: DIA / 2.0 + 1.0, entry_z: THICK, floor_z: THICK - d, through: false, stepped: false }).collect();
        *chip_break = ChipBreak { retract };
    }
    world_on(&j, p, picomax, f, n as f64 * CELL, Some(FLUTE)).unwrap_or_else(|e| panic!("{depths:?}, retract {retract:?}: {e}"))
}

fn path(world: &World) -> Toolpath {
    let e = model::find_by_name(world, "D1").expect("op");
    assert_eq!(camcraft_app::operation::status_of(world, &e), OpStatus::Ok);
    model::toolpath_of(world, &e).expect("cached path").path.clone()
}

/// The cycle Auto gives a hole `depth` deep.
fn kind_of(depth: f64) -> CycleKind {
    if depth <= DIA {
        CycleKind::Drill
    } else if depth <= 4.0 * DIA {
        CycleKind::Peck
    } else {
        CycleKind::Deep
    }
}

/// The Z positions of each Peck hole's chain on the path, from its first peck to its return
/// to R; every hop of it is checked to be the stated retract (never above R).
fn peck_chains(t: &Toolpath) -> Vec<Vec<f64>> {
    let mut cycles: Vec<_> = t.cycles.iter().collect();
    cycles.sort_by_key(|c| c.first_move);
    let mut out = Vec::new();
    for (i, c) in cycles.iter().enumerate() {
        if c.kind != CycleKind::Peck {
            continue;
        }
        let end = cycles.get(i + 1).map_or(t.moves.len(), |n| n.first_move);
        let own: Vec<_> = t.moves[c.first_move..end].iter().take_while(|m| (m.to.x - c.xy.x).abs() < 1e-9 && m.to.z <= c.r_z + 1e-9).collect();
        let mut hops = 0;
        for w in own.windows(2) {
            if w[0].kind == MoveKind::Plunge && w[1].kind == MoveKind::Rapid && w[0].to.z > c.bottom_z + 1e-9 {
                let want = (w[0].to.z + RETRACT).min(c.r_z);
                assert!((w[1].to.z - want).abs() < 1e-9, "a hop of {} at Z{}", w[1].to.z - w[0].to.z, w[0].to.z);
                hops += 1;
            }
        }
        assert!(hops >= 3, "{hops} hops in a hole {} deep", c.r_z - c.bottom_z);
        out.push(own.iter().map(|m| (m.to.z * 1000.0).round() / 1000.0).collect());
    }
    out
}

fn z_words(text: &str) -> Vec<f64> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    for (i, c) in b.iter().enumerate() {
        if *c != b'Z' || (i > 0 && b[i - 1].is_ascii_alphabetic()) {
            continue;
        }
        let rest = &text[i + 1..];
        let end = rest.find(|ch: char| !(ch.is_ascii_digit() || ch == '-' || ch == '+' || ch == '.')).unwrap_or(rest.len());
        if let Ok(v) = rest[..end].parse::<f64>() {
            out.push(v);
        }
    }
    out
}

fn holds_run(zs: &[f64], want: &[f64]) -> bool {
    zs.windows(want.len()).any(|w| w.iter().zip(want).all(|(z, v)| (z - v).abs() < 6e-4))
}

/// Run every shipped post on the holes `depths` in that order; returns the stems that wrote
/// the stated job.
fn audit(depths: &[f64], all: &[(String, String)]) -> Vec<String> {
    let plain = [world(depths, None, false), world(depths, None, true)];
    let stated = [world(depths, Some(RETRACT), false), world(depths, Some(RETRACT), true)];
    let t = path(&stated[0]);
    let mut cycles: Vec<_> = t.cycles.iter().collect();
    cycles.sort_by_key(|c| c.first_move);
    let kinds: Vec<CycleKind> = cycles.iter().map(|c| c.kind).collect();
    assert_eq!(kinds, depths.iter().map(|d| kind_of(*d)).collect::<Vec<_>>(), "{depths:?}");
    for c in &cycles {
        assert_eq!(c.chip_break.retract, (c.kind == CycleKind::Peck).then_some(RETRACT), "{depths:?}: only a Peck hole reads the retract");
    }
    let chains = peck_chains(&t);
    assert_eq!(chains.len(), depths.iter().filter(|d| kind_of(**d) == CycleKind::Peck).count());
    let mut wrote = Vec::new();
    for (stem, cps) in all {
        let which = usize::from(stem.starts_with("heidenhain"));
        let tag = format!("{stem}-{}", depths.iter().map(|d| format!("{d:.0}")).collect::<Vec<_>>().join("-"));
        let Ok(before) = post(&plain[which], cps, &format!("mixed-plain-{tag}")) else {
            assert!(post(&stated[which], cps, &format!("mixed-s-{tag}")).is_err(), "{stem} refuses the document either way");
            continue;
        };
        let program = post(&stated[which], cps, &format!("mixed-stated-{tag}")).unwrap_or_else(|e| panic!("{stem} posts the holes {depths:?} with no retract stated and refuses them with one: {e}"));
        assert!(!program.split_whitespace().any(|w| w == "G73"), "{stem}, {depths:?}: a canned chip-break cycle:\n{program}");
        let zs = z_words(&program);
        for want in &chains {
            assert!(holds_run(&zs, want), "{stem}, {depths:?}: the program does not make the chain {want:?}\n{program}");
        }
        // The canned holes beside the chain are still drilled, and the holes with no Peck
        // cycle post as they did, after the opening of a stated retract.
        each_hole_is_cut(&program, &holes_of(&t)).unwrap_or_else(|e| panic!("{stem}, {depths:?}: {e}\n{program}"));
        if chains.is_empty() {
            super::only_the_opening_is_new(&program, &before).unwrap_or_else(|e| panic!("{stem}, {depths:?}: no hole reads the retract, and {e}\n{program}"));
        }
        wrote.push(stem.clone());
    }
    wrote
}

/// The pre-review's job: floors 16 then 5 below a 20 mm top are a Drill hole before a Peck
/// hole (here 4 and 15 deep). Both orders, every shipped post.
#[test]
fn a_canned_hole_before_or_after_a_stated_peck_hole_posts_on_every_post_that_drills() {
    let all = posts();
    for depths in [[DRILL, PECKED], [PECKED, DRILL]] {
        let wrote = audit(&depths, &all);
        assert!(wrote.len() >= 17 && wrote.iter().any(|s| s == "heidenhain") && wrote.iter().any(|s| s == "heidenhain-klartext"), "{depths:?}: {wrote:?}");
    }
}

/// The three cycles of Auto in one operation, in all six orders, and two Peck holes around a
/// canned one: every shipped post.
#[test]
fn drill_peck_and_deep_holes_of_one_auto_operation_post_in_every_order() {
    let all = posts();
    let orders: [&[f64]; 8] = [
        &[DRILL, PECKED, DEEP],
        &[DRILL, DEEP, PECKED],
        &[PECKED, DRILL, DEEP],
        &[PECKED, DEEP, DRILL],
        &[DEEP, DRILL, PECKED],
        &[DEEP, PECKED, DRILL],
        &[PECKED, DRILL, 10.0],
        &[DRILL, 3.0],
    ];
    std::thread::scope(|s| {
        let lanes: Vec<_> = orders.iter().map(|depths| s.spawn(|| audit(depths, &all))).collect();
        for (lane, depths) in lanes.into_iter().zip(orders) {
            let wrote = lane.join().unwrap_or_else(|e| std::panic::resume_unwind(e));
            assert!(wrote.len() >= 17, "{depths:?}: {wrote:?}");
        }
    });
}
