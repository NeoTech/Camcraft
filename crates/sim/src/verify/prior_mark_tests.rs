//! Pins of the mark acquittal by the program ahead (`super`, #7112): a
//! mark into a faced top is measured from that top, and a mark past it,
//! or beside a part of the top that was never faced, still stands; so
//! does a shank, holder or rapid that meets the stock as it stands. Our
//! own fixtures: made-up blocks on a small lattice.

use super::*;
use crate::cl::MoveKind;
use crate::geometry::Point3;
use crate::stock_sim::Dexel;
use crate::verify::ToolGeom;

/// A 40 x 40 block, top Z 25, faced to Z 24 where `x < faced_to_x`.
fn faced(faced_to_x: f64) -> Dexel {
    let mut d = match Dexel::block(-20.0, -20.0, 20.0, 20.0, 25.0, 0.25) {
        Ok(d) => d,
        Err(e) => panic!("block: {e:?}"),
    };
    for iy in 0..d.ny {
        for ix in 0..d.nx {
            let c = d.center(ix, iy);
            if c.x < faced_to_x
                && let Some(k) = d.col(c)
            {
                d.lower(k, 24.0);
            }
        }
    }
    d
}

/// One feed stroke at `z` from `(x0, 0)` to `(x1, 0)`.
fn stroke(x0: f64, x1: f64, z: f64) -> Toolpath {
    Toolpath {
        moves: vec![Move {
            rotary: None,
            kind: MoveKind::Feed,
            from: Point3::new(x0, 0.0, z),
            to: Point3::new(x1, 0.0, z),
            feed: Some(300.0),
            arc: None,
            axis: None,
        }],
        cycles: Vec::new(),
        notes: Vec::new(),
        comps: Vec::new(),
        threads: Vec::new(),
        probes: Vec::new(),
        breaks: Vec::new(),
        plasma: None,
        skipped: 0,
        lost: Vec::new(),
    }
}

fn judged(path: &Toolpath, grid: &Dexel, budget: f64) -> Vec<Warning> {
    let mut w = vec![Warning::Gouge { at: 0 }];
    acquit_marks_by_prior(path, &Columns::of_grid(grid), 1.0, budget, 0.01, &mut w);
    w
}

#[test]
fn a_mark_of_its_budget_into_a_faced_top_is_acquitted() {
    // 0.25 under the faced top Z 24; 1.25 under the raw top Z 25.
    assert!(judged(&stroke(-10.0, 5.0, 23.75), &faced(20.0), 0.25).is_empty());
}

#[test]
fn a_mark_past_its_budget_under_the_faced_top_still_stands() {
    assert_eq!(judged(&stroke(-10.0, 5.0, 23.5), &faced(20.0), 0.25), vec![Warning::Gouge { at: 0 }]);
}

#[test]
fn a_mark_that_reaches_the_unfaced_top_still_stands() {
    // The stroke ends 0.5 short of the unfaced half: the disc meets Z 25.
    assert_eq!(judged(&stroke(-10.0, -0.5, 23.75), &faced(0.0), 0.25), vec![Warning::Gouge { at: 0 }]);
    // Clear of it by more than the radius and a cell, it is acquitted.
    assert!(judged(&stroke(-10.0, -1.5, 23.75), &faced(0.0), 0.25).is_empty());
}

#[test]
fn other_convictions_and_unreadable_inputs_stand() {
    let grid = faced(20.0);
    let path = stroke(-10.0, 5.0, 23.75);
    let mut w = vec![Warning::RapidInStock { at: 0 }, Warning::Gouge { at: 3 }];
    acquit_marks_by_prior(&path, &Columns::of_grid(&grid), 1.0, 0.25, 0.01, &mut w);
    assert_eq!(w, vec![Warning::RapidInStock { at: 0 }, Warning::Gouge { at: 3 }], "a foreign law or a missing move");
    for (r, budget) in [(f64::NAN, 0.25), (0.0, 0.25), (1.0, f64::INFINITY), (1.0, -0.1)] {
        let mut w = vec![Warning::Gouge { at: 0 }];
        acquit_marks_by_prior(&path, &Columns::of_grid(&grid), r, budget, 0.01, &mut w);
        assert_eq!(w, vec![Warning::Gouge { at: 0 }], "radius {r}, budget {budget}");
    }
    let mut posed = path.clone();
    posed.moves[0].axis = Some([0.0, 0.6, 0.8]);
    assert_eq!(judged(&posed, &grid, 0.25), vec![Warning::Gouge { at: 0 }]);
}

/// 1.5 of flute at radius 1 under a shank of radius 3, 20 long, and a
/// holder of radius 10.
fn short_cutter() -> Cutter {
    Cutter::flat(&ToolGeom {
        radius: 1.0,
        nose_radius: 0.0,
        flute_len: 1.5,
        shank_radius: 3.0,
        shank_len: 20.0,
        holder_radius: 10.0,
        holder_len: 40.0,
    })
}

const SHANK: Warning = Warning::ShankHit { at: 0, part: true, point: None, short_mm: 0.0 };

/// Whether the stack conviction `w` of `path` still stands on `grid`.
fn stands(path: &Toolpath, grid: &Dexel, w: Warning) -> bool {
    let mut warns = vec![w];
    acquit_mark_stack_by_prior(path, &Columns::of_grid(grid), &short_cutter(), 1.0, &mut warns);
    !warns.is_empty()
}

/// `path` and a rapid from its end to `to`.
fn then_rapid(mut path: Toolpath, to: Point3) -> Toolpath {
    let from = path.moves[0].to;
    path.moves.push(Move { rotary: None, kind: MoveKind::Rapid, from, to, feed: None, arc: None, axis: None });
    path
}

#[test]
fn a_shank_over_the_faced_top_is_acquitted_and_one_in_it_stands() {
    // Shank bottom at 25.25 and 24.0 over the faced top 24, then at 23.75.
    for (z, held) in [(23.75, false), (22.5, false), (22.25, true)] {
        assert_eq!(stands(&stroke(-10.0, 5.0, z), &faced(20.0), SHANK), held, "tip Z {z}");
    }
}

#[test]
fn the_shank_reads_its_own_disc_and_not_the_cutters() {
    // Shank bottom at 24.75: under the unfaced top 25 at X 0.
    assert!(stands(&stroke(-10.0, -2.0, 23.25), &faced(0.0), SHANK), "the shank (radius 3) reaches the unfaced half");
    assert!(!stands(&stroke(-10.0, -3.5, 23.25), &faced(0.0), SHANK), "clear of it by more than the shank and a cell");
}

#[test]
fn a_lift_out_of_the_mark_is_acquitted_only_from_the_cut_and_over_the_flutes() {
    let up = Point3::new(5.0, 0.0, 40.0);
    let rapid = Warning::RapidInPart { at: 1 };
    assert!(!stands(&then_rapid(stroke(-10.0, 5.0, 23.75), up), &faced(20.0), rapid), "the flutes stand over the faced top");
    assert!(stands(&then_rapid(stroke(-10.0, 5.0, 22.25), up), &faced(20.0), rapid), "the shank stands in it");
    let mut loose = then_rapid(stroke(-10.0, 5.0, 23.75), up);
    loose.moves[0].kind = MoveKind::Rapid;
    assert!(stands(&loose, &faced(20.0), rapid), "no cut made this kerf");
}

#[test]
fn a_traverse_is_acquitted_only_with_its_tip_over_the_faced_top() {
    let rapid = Warning::RapidInPart { at: 1 };
    let over = |z: f64| then_rapid(stroke(-10.0, -5.0, z), Point3::new(5.0, 0.0, z));
    assert!(!stands(&over(24.0), &faced(20.0), rapid));
    assert!(stands(&over(23.9), &faced(20.0), rapid));
}

#[test]
fn a_stack_conviction_stands_on_an_unreadable_input() {
    let grid = faced(20.0);
    let path = stroke(-10.0, 5.0, 23.75);
    assert!(stands(&path, &grid, Warning::Gouge { at: 0 }), "a foreign law");
    assert!(stands(&path, &grid, Warning::ShankHit { at: 3, part: true, point: None, short_mm: 0.0 }), "a missing move");
    let mut posed = path.clone();
    posed.moves[0].axis = Some([0.0, 0.6, 0.8]);
    assert!(stands(&posed, &grid, SHANK), "a posed move");
    let mut warns = vec![SHANK];
    acquit_mark_stack_by_prior(&path, &Columns::of_grid(&grid), &short_cutter(), f64::NAN, &mut warns);
    assert_eq!(warns, vec![SHANK]);
}
