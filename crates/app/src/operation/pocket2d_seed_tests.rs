//! #8894: a new 2D Pocket starts with a stepover its own check accepts, for
//! every catalog tool the kind takes, and a stepover that was already
//! accepted is never moved. Provenance: our own law pins over
//! `seed_for_tool` and `waterline_reach::check`.

use super::*;
use crate::operation::{seed_for_tool, seed_params, KindInfo, OpType};
use crate::tools::catalog;

fn stepover_of(p: &OpParams) -> f64 {
    match p {
        OpParams::Pocket { stepover, .. } => *stepover,
        _ => f64::NAN,
    }
}

fn tool_named(name: &str) -> Tool {
    catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog tool")
}

/// A new 2D Pocket for `tool`, through the one seed chain every site uses.
fn seeded(tool: &Tool) -> OpParams {
    let world = crate::world::new_world();
    let mut p = seed_params(OpType::Pocket.ordinal());
    seed_for_tool(&world, &mut p, tool);
    p
}

/// The law: for every catalog tool the kind accepts, the seeded params are
/// never refused by `waterline_reach::check`, and the stepover stays a
/// positive width that is no wider than the tool.
#[test]
fn the_seeded_pocket2d_stepover_is_never_refused_for_any_accepted_catalog_tool() {
    let kinds = KindInfo::ALL[OpType::Pocket.ordinal()].tool_kinds;
    let mut seen = 0;
    for (name, tool) in catalog() {
        if !kinds.contains(&tool.kind) {
            continue;
        }
        seen += 1;
        let p = seeded(&tool);
        let s = stepover_of(&p);
        assert!(check(&tool, &p).is_ok(), "{name}: seeded {s} mm is refused: {:?}", check(&tool, &p));
        assert!(s > 0.0 && s <= tool.diameter + 1e-9, "{name}: seeded {s} mm outside (0, {}]", tool.diameter);
        assert!((s * 1e3 - (s * 1e3).round()).abs() < 1e-6, "{name}: {s} mm is not a whole micrometre");
        assert!(s <= 3.0, "{name}: the seed never widens past the 3.0 mm start, got {s}");
    }
    assert!(seen > 10, "the catalog holds the tools the kind takes ({seen})");
}

/// The issue's exact repro: the 6 mm bull-nose with a 1 mm corner radius
/// (4 mm flat) took 3.0 mm, which Auto reads in the ring tier (limit 2.0
/// mm). The clamp lands on the ring limit, and that value is accepted.
#[test]
fn the_issues_bb_0600_r1_repro_seeds_the_ring_limit() {
    let tool = tool_named("BB-0600-R1");
    let mut raw = seed_params(OpType::Pocket.ordinal());
    assert_eq!(stepover_of(&raw), 3.0);
    assert!(check(&tool, &raw).is_err(), "the unseeded start is the refused one");
    seed_pocket2d_stepover_for_tool(&mut raw, &tool);
    assert_eq!(stepover_of(&raw), 2.0);
    assert!(check(&tool, &raw).is_ok());
}

/// A tool whose 3.0 mm start is accepted keeps it.
#[test]
fn a_tool_that_takes_the_start_keeps_3_mm() {
    assert_eq!(stepover_of(&seeded(&tool_named("EM-0600-4FL"))), 3.0);
}

/// A clamp to the row limit that lands in the ring tier is judged again:
/// a tool with a row limit over half the diameter and a ring limit under
/// the seed still ends accepted (the issue's "a point for the fix").
#[test]
fn a_clamp_never_lands_in_a_tier_that_refuses_it() {
    for flat_shave in [0.0, 0.2, 0.5, 0.7371, 1.0, 1.9, 2.4, 2.9] {
        let mut tool = tool_named("BB-0600-R1");
        tool.corner_r = flat_shave;
        let p = seeded(&tool);
        assert!(check(&tool, &p).is_ok(), "corner radius {flat_shave}: {:?}", check(&tool, &p));
        // A clamped value is a whole micrometre, as the refusal text words its limit.
        let s = stepover_of(&p);
        assert!((s * 1e3 - (s * 1e3).round()).abs() < 1e-6, "corner radius {flat_shave}: {s} mm");
    }
}

/// Where the row limit is over half the diameter, the rows are laid at it: a
/// 3.5 mm bull-nose with a 2.5 mm flat starts at 2.5 mm, not at the 1.25 mm of
/// the rings.
#[test]
fn a_row_limit_over_half_the_diameter_is_taken_before_the_ring_limit() {
    let mut tool = tool_named("BB-0600-R1");
    (tool.diameter, tool.corner_r) = (3.5, 0.5);
    let raw = seed_params(OpType::Pocket.ordinal());
    assert!(check(&tool, &raw).is_err(), "the 3.0 mm start is over the row limit");
    let p = seeded(&tool);
    assert!((stepover_of(&p) - 2.5).abs() < 1e-9, "{}", stepover_of(&p));
    assert!(check(&tool, &p).is_ok());
}

/// No other kind moves, and a tool with no usable diameter leaves the seed.
#[test]
fn only_the_2d_pocket_moves_and_a_degenerate_tool_leaves_the_seed() {
    let tool = tool_named("BB-0600-R1");
    for kind in (0..KindInfo::ALL.len()).filter(|k| *k != OpType::Pocket.ordinal()) {
        let before = seed_params(kind);
        let mut p = before.clone();
        seed_pocket2d_stepover_for_tool(&mut p, &tool);
        assert_eq!(p, before, "kind {kind}");
    }
    for d in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let mut p = seed_params(OpType::Pocket.ordinal());
        let t = Tool { diameter: d, ..tool.clone() };
        seed_pocket2d_stepover_for_tool(&mut p, &t);
        assert_eq!(stepover_of(&p), 3.0, "diameter {d}");
    }
}

/// A stepover the check takes at its start is kept: only the first
/// candidate (the seed held to the diameter) does that for a strategy whose
/// limit is looser than the row limit. An Adaptive pocket on a 3 mm ball-nose
/// (row limit under the 3.0 mm start) is never refused, so it keeps 3.0 mm;
/// without the first candidate the row-limit cap would shrink it for no reason.
#[test]
fn a_start_the_check_accepts_is_kept_even_where_the_row_limit_is_under_it() {
    let mut tool = tool_named("BB-0600-R1");
    tool.diameter = 3.0;
    tool.corner_r = 1.5;
    assert!(limit(&tool) * 2.0 < 3.0, "the fixture's row limit is under the start: {}", limit(&tool) * 2.0);
    let how = crate::machining2d::PocketStrategy::Adaptive;
    let mut p = seed_params(OpType::Pocket.ordinal());
    if let OpParams::Pocket { strategy, .. } = &mut p {
        *strategy = how;
    }
    assert!(check(&tool, &p).is_ok(), "{how:?} at 3.0 mm is accepted");
    seed_pocket2d_stepover_for_tool(&mut p, &tool);
    assert_eq!(stepover_of(&p), 3.0, "{how:?} keeps the start");
}
