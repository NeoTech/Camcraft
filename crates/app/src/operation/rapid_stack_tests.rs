//! #9450: direct unit pins for `rapid_stack::judge` on pattern-folder copies of a round stock.
//! Calls `rapid_stack::judge` without `rapid_copies::judge` so the second reading of #9281
//! cannot mask regressions in `TrueStock::at_copies` (`cover` vs `solids`).

use super::*;
use crate::cl::{Move, MoveKind};
use crate::geometry::stock::stock_mesh;
use crate::geometry::stock_cover::round_cover;
use crate::stock::StockShape;
use crate::verify::ToolGeom;

const SIDE_DEG: f64 = 84.375;

fn round_and_cover() -> (Vec<Triangle>, Vec<Triangle>) {
    let shape = StockShape::Cylinder { diameter: 100.0, height: 30.0 };
    let mesh = stock_mesh(&shape).expect("cylinder mesh");
    let cover = round_cover(&shape).expect("round cover");
    (mesh, cover)
}

fn hop_path(a: (f64, f64), b: (f64, f64)) -> Toolpath {
    let mut path = Toolpath::default();
    path.moves.push(Move {
        kind: MoveKind::Rapid,
        from: Point3::new(a.0, a.1, 12.0),
        to: Point3::new(b.0, b.1, 12.0),
        feed: None,
        arc: None,
        axis: None,
        rotary: None,
    });
    path
}

fn tool_geom() -> ToolGeom {
    ToolGeom {
        radius: 3.0,
        nose_radius: 0.0,
        flute_len: 8.0,
        shank_radius: 3.0,
        shank_len: 4.0,
        holder_radius: 10.0,
        holder_len: 25.0,
    }
}

fn beside(r: f64, angle_deg: f64, deep: f64) -> ((f64, f64), (f64, f64)) {
    let (s, c) = angle_deg.to_radians().sin_cos();
    let (q, l) = (r + 10.0 - deep, r + 11.0);
    ((q * c - l * s, q * s + l * c), (q * c + l * s, q * s - l * c))
}

fn judge_with_copies(places: Vec<[f64; 3]>, a: (f64, f64), b: (f64, f64)) -> Vec<Warning> {
    let (mesh, cover) = round_and_cover();
    let tool = tool_geom();
    let cx = VerifyContext {
        tool: &tool,
        stock_top_z: 30.0,
        clearance_z: 55.0,
        z_tol: 1e-3,
        ..VerifyContext::default()
    };
    let carried = TrueStock {
        carried: None,
        cover: Some(cover),
        boxed: false,
        places,
        too_many: false,
        cut_before: false,
        stretch: 1.0,
        cuts: None,
        behind: ClippedBlocks::NONE,
    };
    let raw = RawStock {
        solid: Some(&mesh),
        known: true,
        excess: 0.0,
        carried: &carried,
    };
    let mut warns = Vec::new();
    judge(&hop_path(a, b), &cx, &[], &raw, None, &mut warns);
    warns
}

/// Copy 1 is 5 mm clear of the round; copy 2 sits 0.1 mm inside the true round past its flat mesh side.
/// Pins `cover` (not `solids`) in `TrueStock::at_copies`.
#[test]
fn rapid_stack_judge_reads_copy_against_round_cover_not_mesh() {
    let (s, c) = SIDE_DEG.to_radians().sin_cos();
    let by = 5.1;
    let (a, b) = beside(50.0, SIDE_DEG, -5.0);
    let warns = judge_with_copies(vec![[0.0; 3], [-by * c, -by * s, 0.0]], a, b);
    assert!(
        warns.iter().any(|w| matches!(w, Warning::ShankHit { at: 0, .. })),
        "expected rapid_stack::judge to catch copy 2 in the true round past its mesh: {warns:?}"
    );
    let by_clear = 4.7;
    let clear = judge_with_copies(vec![[0.0; 3], [-by_clear * c, -by_clear * s, 0.0]], a, b);
    assert!(clear.is_empty(), "expected clear copy to pass: {clear:?}");
}

/// Two Ø100 rounds 100.2 mm apart do not meet, while their wider covers overlap.
/// Pins `solids` (not `cover`) deciding which copies share a block in `TrueStock::at_copies`.
#[test]
fn rapid_stack_judge_keeps_two_rounds_separate_when_only_covers_overlap() {
    let (a, b) = ((-61.0, 62.0), (61.0, 62.0));
    let warns = judge_with_copies(vec![[0.0; 3], [0.0, 100.2, 0.0]], a, b);
    assert!(
        warns.iter().any(|w| matches!(w, Warning::ShankHit { at: 0, .. })),
        "expected rapid_stack::judge to keep the two rounds separate: {warns:?}"
    );
    let far = judge_with_copies(vec![[0.0; 3], [0.0, 200.0, 0.0]], a, b);
    assert!(far.is_empty(), "expected far rounds to stay clear: {far:?}");
}
