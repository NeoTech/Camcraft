//! The unit tests of `budget`: the channel work model, the geometry and pair budgets.

use super::*;

#[test]
fn a_long_band_needs_far_more_work_than_a_short_slot() {
    // The 60 x 14 slot (center 50 x 4) and the 14 mm band round a
    // 60 x 50 part (center ~275 x 4), D10 at the default load.
    let cap = 1.5 * 2.0 * 5.0 * crate::load::DEFAULT_OPTIMAL_LOAD;
    let (slot, _) = least_work(channel_len(200.0, 2.0), cap, 5.0);
    let (band, revs) = least_work(channel_len(1100.0, 2.0), cap, 5.0);
    assert!(slot < 0.1 * LEAST_WORK_MAX && band > 1.5 * LEAST_WORK_MAX, "slot {slot}, band {band}");
    let text = too_long(14.0, 275.0, revs);
    assert!(text.contains("14.0 mm wide"), "{text}");
    assert!(text.contains("a long narrow channel") && text.contains("; at this load one adaptive spiral"), "{text}");
    assert!(!text.contains("band round a part"), "{text}");
    // A wide pocket round a small island (200 x 150, island 10, tool 4)
    // is no channel; the ratio boundary is 5 (#8691).
    let wide = too_long(89.3, 333.0, 50.0);
    assert!(!wide.contains("narrow channel") && wide.contains("89.3 mm across") && wide.contains("too much work"), "{wide}");
    assert!(too_long(10.0, 50.0, 9.0).contains("a long narrow channel 10.0 mm wide"));
    assert!(!too_long(10.0, 49.9, 9.0).contains("narrow channel"));
    // The plain text, number by number (an island job of 88.0 mm, 333 mm: +1 on
    // the length, the revolutions or the ring turns this red).
    let plain = channel_refusal(26_640.0, (4.0, 40.0), 0.5, 4.0).expect("plain refusal");
    assert_eq!(plain, "is refused: one adaptive spiral's path here is about 333 mm long and 88.0 mm across; at this load it would need at least 333 revolutions, each round a ring up to ~666 mm long: too much work to plan (use another strategy)");
    assert_eq!(channel_len(10.0, 0.0), f64::INFINITY);
}

#[test]
fn a_t_pocket_pick_near_a_wall_is_not_misread_as_a_narrow_band() {
    use crate::geo2d::{Loop, Point2};
    // #8298 T pocket (inset by tool radius 4 mm: bar 92x22, stem 22x66).
    let t = Loop::new(vec![
        Point2::new(-11.0, -46.0),
        Point2::new(11.0, -46.0),
        Point2::new(11.0, 24.0),
        Point2::new(46.0, 24.0),
        Point2::new(46.0, 46.0),
        Point2::new(-46.0, 46.0),
        Point2::new(-46.0, 24.0),
        Point2::new(-11.0, 24.0),
    ])
    .expect("T loop");
    let reg = Region::new(vec![t]).expect("T region");
    let hw = channel_half_width(&reg);
    // True average half-width is ~9.6 mm, much wider than a 4 mm wall pick.
    assert!(hw > 8.0 && hw < 12.0, "unexpected half-width {hw}");
    let cap = 1.5 * 2.0 * 4.0 * crate::load::DEFAULT_OPTIMAL_LOAD;
    let (old_work, _) = least_work(channel_len(reg.area(), 4.0), cap, 4.0);
    let (new_work, _) = least_work(channel_len(reg.area(), hw), cap, 4.0);
    assert!(old_work > 5.0 * new_work, "average half-width drastically reduces the false channel estimate: old={old_work}, new={new_work}");
    // At default load (cap ~ 1.8 mm) the inset T still needs ~2.4k tool radii
    // (> LEAST_WORK_MAX = 2000), recorded in docs/decisions/8298-adaptive-t-pocket-channel.md.
    assert!(new_work > LEAST_WORK_MAX && new_work < 3_000.0, "unexpected new_work {new_work}");
    // The refusal for this T pocket reads as a long narrow channel at this load.
    // Through the caller's helper (the width of `grow`): a 4 mm wall pick.
    let text = channel_refusal(reg.area(), (4.0, hw), cap, 4.0).expect("T pocket refused");
    assert!(text.contains("a long narrow channel 27.4 mm wide"), "{text}");
    assert!(!text.contains("round a part"), "{text}");
}

#[test]
fn the_geometry_budget_refuses_by_name_and_saturates() {
    let Ok(sq) = crate::geo2d::Loop::new(vec![
        crate::geo2d::Point2::new(0.0, 0.0),
        crate::geo2d::Point2::new(1.0, 0.0),
        crate::geo2d::Point2::new(1.0, 1.0),
        crate::geo2d::Point2::new(0.0, 1.0),
    ]) else {
        panic!("square")
    };
    let Ok(reg) = Region::new(vec![sq]) else { panic!("region") };
    let w = Work::default();
    w.add_len(f64::NAN);
    w.add_geometry(&[&reg, &reg]);
    assert_eq!(w.verts(), 8);
    assert!(w.over(5.0, 3).is_none());
    w.add_len(WORK_MAX * 5.0 + 1.0);
    assert!(w.over(5.0, 3).is_some_and(|m| m.contains("planning budget after 3 revolutions")));
    // Heavy geometry over a short walk (a finely tessellated outline
    // nearly done) is law 2's alone; past `GEOM_LEN` it is refused.
    let w = Work::default();
    w.verts.set(GEOM_MAX);
    w.add_len(GEOM_LEN * 5.0 - 1.0);
    assert!(w.over(5.0, 9).is_none());
    w.add_geometry(&[&reg]);
    assert!(w.over(5.0, 9).is_none(), "the bore's kind: heavy, short");
    w.add_len(2.0);
    let Some(m) = w.over(5.0, 9) else { panic!("over the geometry budget") };
    assert!(m.contains("planning budget after 9 revolutions") && m.contains("too detailed and its path too long") && m.contains("both limits passed"), "{m}");
    assert!(m.contains("(limit 600 k)") && m.contains("(limit 5.0 k)"), "{m}");
    w.verts.set(u64::MAX);
    w.add_geometry(&[&reg]);
    assert_eq!(w.verts(), u64::MAX);
}

/// Issue #1051: a margin attempt is held to the budget on its own.
/// Summed over the attempts, a plan whose first margin ran out after
/// 22.5 k r was refused 7.6 k r into its second; the same plan
/// finishing inside its first margin (22.3 k r) was kept.
#[test]
fn each_margin_attempt_is_held_to_the_budget_on_its_own() {
    let (r, w) = (3.0, Work::default());
    w.add_len(22_455.0 * r);
    w.verts.set(380_448);
    assert!(w.over(r, 144).is_none(), "the first attempt is within both laws");
    w.attempt();
    assert_eq!((w.verts(), w.len.get()), (0, 0.0), "the next attempt counts from nothing");
    w.add_len(24_639.0 * r);
    w.verts.set(398_169);
    assert!(w.over(r, 150).is_none(), "the second attempt is not refused for what the first spent");
    // ... and each attempt is still refused past its own limits.
    w.add_len((WORK_MAX - 24_639.0) * r + 1.0);
    assert!(w.over(r, 151).is_some_and(|m| m.contains("planning budget after 151 revolutions")));
    w.attempt();
    w.verts.set(GEOM_MAX + 1);
    w.add_len(GEOM_LEN * r + 1.0);
    assert!(w.over(r, 9).is_some_and(|m| m.contains("both limits passed")));
}

/// A NaN (or non-positive) revolution length is degenerate input: it
/// neither refuses the plan nor switches law 2 off. Before #850 a NaN
/// poisoned the sum and no later revolution was ever refused.
#[test]
fn a_nan_length_neither_refuses_nor_disables_the_budget() {
    let w = Work::default();
    for bad in [f64::NAN, f64::INFINITY, -1.0, 0.0] {
        w.add_len(bad);
    }
    assert!(w.over(5.0, 1).is_none(), "nothing real was walked");
    w.add_len(WORK_MAX * 5.0 - 1.0);
    assert!(w.over(5.0, 2).is_none());
    w.add_len(f64::NAN);
    w.add_len(2.0);
    assert!(w.over(5.0, 3).is_some_and(|m| m.contains("planning budget after 3 revolutions")), "law 2 still refuses");
}
